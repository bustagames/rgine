//! Exercise public behavior independently of the rendering and scripting backends.
use anyhow::Result;
use rgine_runtime::{AudioMixer, PixelGrid, PixelLock, PresentationPool, Viewport};
#[cfg(any(feature = "sqlite", feature = "game-modules"))]
use serde_json::json;

#[test]
fn retro_layout_keeps_the_locked_axis_and_a_nonempty_safe_area() {
    for (base_w, base_h) in [(160, 144), (256, 224), (320, 180), (17, 9)] {
        for (width, height) in [(1, 1), (97, 53), (399, 871), (1280, 720), (3840, 2160)] {
            let surface = Viewport {
                width,
                height,
                insets: [height / 4, width / 5, height / 3, width / 6],
            };
            for lock in [
                PixelLock::Width,
                PixelLock::Height,
                PixelLock::Fit,
                PixelLock::Expand,
            ] {
                let layout = PixelGrid {
                    width: base_w,
                    height: base_h,
                    lock,
                }
                .layout(surface);
                let v = layout.viewport;
                let [top, right, bottom, left] = v.insets;
                assert!(top + bottom < v.height && left + right < v.width);
                if matches!(lock, PixelLock::Width | PixelLock::Fit) {
                    assert_eq!(v.width, base_w);
                }
                if matches!(lock, PixelLock::Height | PixelLock::Fit) {
                    assert_eq!(v.height, base_h);
                }
                assert!(layout.scale.is_finite() && layout.scale > 0.);
                if layout.scale >= 1. {
                    assert_eq!(layout.scale.fract(), 0.);
                }
                for (pixels, logical, offset) in [
                    (width, v.width, layout.left),
                    (height, v.height, layout.top),
                ] {
                    let used = (f64::from(logical) * layout.scale).round() as u32;
                    if logical > 1 {
                        assert!(used <= pixels);
                    }
                    assert_eq!(offset, pixels.saturating_sub(used) / 2);
                }
            }
        }
    }
}

#[test]
fn render_block_size_does_not_change_audio_or_reuse_stale_samples() -> Result<()> {
    let sound = include_bytes!("../../../fixtures/contracts/click.wav");
    for rate in [8000, 44100, 48000, 192000] {
        let mut mixer = AudioMixer::new(rate, 2)?;
        assert!(mixer.play_wav(sound, f32::NAN, 0.).is_err());
        assert!(mixer.play_wav(sound, 1., -1.1).is_err());
        let mut whole = vec![[f32::NAN; 2]; 65536];
        let mut split = whole.clone();
        for size in [whole.len(), 37] {
            mixer.play_wav(sound, 4., -0.6)?;
            mixer.play_wav(sound, 4., 0.6)?;
            assert!(mixer.play_wav(sound, 1., 0.).is_err());
            let output = if size == 37 { &mut split } else { &mut whole };
            for block in output.chunks_mut(size) {
                mixer.render(block);
            }
            assert_eq!(mixer.active_voices(), 0);
        }
        assert!(whole.iter().flatten().all(|v| (-1.0..=1.0).contains(v)));
        assert!(whole.iter().flatten().any(|&v| v.abs() > 0.01));
        assert_eq!(whole.last(), Some(&[0., 0.]));
        assert!(
            whole == split,
            "audio changed at callback boundaries for {rate} Hz"
        );
    }
    Ok(())
}

#[test]
fn repeated_pool_reuse_preserves_capacity_and_invalidates_each_generation() -> Result<()> {
    let mut pool = PresentationPool::new(16)?;
    for cycle in 0..1000 {
        let handles: Vec<_> = (0..16)
            .map(|i| pool.insert(cycle * 16 + i).unwrap())
            .collect();
        assert_eq!(pool.insert(-1), Err(-1));
        for (i, &handle) in handles.iter().enumerate().step_by(2) {
            assert_eq!(pool.remove(handle), Some(cycle * 16 + i as i32));
            assert_eq!(pool.remove(handle), None);
        }
        for _ in 0..8 {
            pool.insert(-2).unwrap();
        }
        for &handle in handles.iter().step_by(2) {
            assert!(pool.get(handle).is_none());
        }
        assert_eq!(pool.iter().count(), 16);
        pool.clear();
        assert!(handles.iter().all(|&handle| pool.get(handle).is_none()));
        assert_eq!(pool.stats().active, 0);
        assert_eq!(pool.stats().high_water, 16);
        assert_eq!(pool.stats().rejected_insertions, (cycle + 1) as u64);
    }
    Ok(())
}

#[cfg(feature = "sqlite")]
#[test]
fn independent_save_connections_deduplicate_concurrent_claims_and_protect_newer_data() -> Result<()>
{
    use rgine_runtime::saves::Saves;
    use std::sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
    };
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("save.sqlite");
    let connections = (0..4)
        .map(|_| Saves::open(&path))
        .collect::<Result<Vec<_>>>()?;
    let ready = Arc::new(Barrier::new(connections.len()));
    let calls = Arc::new(AtomicUsize::new(0));
    let workers: Vec<_> = connections
        .into_iter()
        .map(|mut db| {
            let ready = ready.clone();
            let calls = calls.clone();
            std::thread::spawn(move || {
                ready.wait();
                db.transact("main", "claim", 2, |version, state| {
                    assert_eq!(version, 0);
                    assert!(state.is_null());
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(json!({"credits":42}))
                })
            })
        })
        .collect();
    for worker in workers {
        assert_eq!(worker.join().unwrap()?, json!({"credits":42}));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let mut db = Saves::open(&path)?;
    assert!(
        db.transact("main", "claim", 3, |_, _| panic!(
            "schema conflict ran update"
        ))
        .is_err()
    );
    assert!(
        db.transact("main", "legacy", 1, |_, _| panic!("downgrade ran update"))
            .is_err()
    );
    db.transact("other", "claim", 1, |_, _| Ok(json!({"credits":7})))?;
    assert_eq!(db.load("main")?, Some((2, json!({"credits":42}))));
    assert_eq!(db.load("other")?, Some((1, json!({"credits":7}))));
    Ok(())
}

#[cfg(feature = "game-modules")]
#[test]
fn entity_activation_survives_reload_and_rejects_partial_updates() -> Result<()> {
    use rgine_module_api::{
        CommandV1, GameModuleV1, ModuleErrorV1, ModuleV1, StateV1, TickInputV1, TickOutputV1,
    };
    use rgine_runtime::{Input, LinkedModule, Project, Session};

    struct Activity;
    impl GameModuleV1 for Activity {
        fn update(
            &self,
            input: TickInputV1,
            state: StateV1,
        ) -> std::result::Result<TickOutputV1, ModuleErrorV1> {
            let mut output = TickOutputV1::state(state.into_value());
            let active = if input.action("off") {
                Some(false)
            } else if input.action("on") || input.action("bad") {
                Some(true)
            } else {
                None
            };
            if let Some(active) = active {
                output.request(CommandV1::Active {
                    entity: "panel".into(),
                    active,
                })?;
            }
            if input.action("bad")
                || input
                    .data
                    .as_ref()
                    .is_some_and(|data| data["bad_enter"] == true)
            {
                output.request(CommandV1::Active {
                    entity: "unknown".into(),
                    active: false,
                })?;
            }
            Ok(output)
        }
    }
    static ACTIVITY: ModuleV1 = ModuleV1 {
        id: "activity",
        state_version: 1,
        create: || Box::new(Activity),
    };
    static LINKED: [LinkedModule; 1] = [LinkedModule {
        module: &ACTIVITY,
        source: "test",
    }];
    #[unsafe(no_mangle)]
    fn rgine_game_modules() -> &'static [LinkedModule] {
        &LINKED
    }

    let scene = json!({
        "id": "room", "version": 1, "gameplay": "activity",
        "spawn": [0, 0.9, 0], "entities": [{
            "id": "panel", "position": [0, 1.2, -1],
            "components": {"bounds": [2, 2, 0.2], "solid": true}
        }]
    });
    let load = |scene: &serde_json::Value| {
        Project::read(|path| match path {
            "game.toml" => Ok(br#"version = 1
name = "Room"
description = "Entity activity contract"
entry = "room"
actions = ["off", "on", "bad"]
[scenes]
room = "room.json"
[[modules]]
id = "activity"
interface = "v1"
state_version = 1
scenes = ["room"]
capabilities = ["presentation"]
"#
            .to_vec()),
            "room.json" => Ok(serde_json::to_vec(scene)?),
            _ => anyhow::bail!("unknown fixture source {path}"),
        })
    };
    let action = |name: &str| Input {
        actions: vec![name.into()],
        ..Default::default()
    };
    let mut session = Session::start(load(&scene)?, 1)?;
    assert_eq!(session.snapshot()["target"], "panel");

    session.step(&action("off"))?;
    let disabled = session.snapshot();
    assert_eq!(disabled["target"], serde_json::Value::Null);
    assert_eq!(disabled["inactiveEntities"], json!(["panel"]));
    assert!(!session.frame.entity_active("panel"));

    let error = session.step(&action("bad")).unwrap_err();
    assert!(error.to_string().contains("unknown entity unknown"));
    assert_eq!(session.snapshot(), disabled);

    let mut invalid_enter = scene.clone();
    invalid_enter["data"] = json!({"bad_enter":true});
    assert!(session.reload(load(&invalid_enter)?).is_err());
    assert_eq!(session.snapshot(), disabled);

    let mut compatible = scene.clone();
    compatible["data"] = json!({"edition":2});
    session.reload(load(&compatible)?)?;
    assert_ne!(
        session.snapshot()["appliedRevision"],
        disabled["appliedRevision"]
    );
    assert_eq!(session.snapshot()["inactiveEntities"], json!(["panel"]));

    session.step(&action("on"))?;
    assert_eq!(session.snapshot()["target"], "panel");
    assert!(session.snapshot().get("inactiveEntities").is_none());

    session.step(&action("off"))?;
    let mut removed = scene.clone();
    removed["entities"] = json!([]);
    session.reload(load(&removed)?)?;
    assert!(session.snapshot().get("inactiveEntities").is_none());
    session.reload(load(&scene)?)?;
    assert_eq!(session.snapshot()["target"], "panel");
    Ok(())
}
