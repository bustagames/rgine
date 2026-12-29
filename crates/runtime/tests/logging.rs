//! Suppressing committed gameplay logs adds no allocations in release mode.
use anyhow::Result;
use rgine_module_api::{
    CommandV1, GameModuleV1, ModuleErrorV1, ModuleV1, PhaseV1, StateV1, TickInputV1, TickOutputV1,
};
use rgine_runtime::LinkedModule;
use rgine_runtime::{BuildMode, Input, Project, Session};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local!(static ALLOCATIONS: Cell<u64> = const { Cell::new(0) });

struct Counter;

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTER: Counter = Counter;

const TICKS: u32 = 120;

struct LoggingProbe;
impl GameModuleV1 for LoggingProbe {
    fn update(
        &self,
        input: TickInputV1,
        state: StateV1,
    ) -> std::result::Result<TickOutputV1, ModuleErrorV1> {
        let mut output = TickOutputV1::state(state.into_value());
        let message = match input.phase {
            PhaseV1::Enter => "entered",
            PhaseV1::Reload => "reloaded",
            PhaseV1::Step => "fixed message",
        };
        output.request(CommandV1::Log(message.into()))?;
        Ok(output)
    }
}

static MODULE: ModuleV1 = ModuleV1 {
    id: "logging",
    state_version: 1,
    create: || Box::new(LoggingProbe),
};
static LINKED: [LinkedModule; 1] = [LinkedModule {
    module: &MODULE,
    source: "test",
}];

#[unsafe(no_mangle)]
fn rgine_game_modules() -> &'static [LinkedModule] {
    &LINKED
}

fn project() -> Result<Project> {
    Project::read(|path| {
        Ok(match path {
            "game.toml" => br#"version=1
name="Logging"
description="Committed gameplay logging"
entry="stage"
actions=[]
[scenes]
stage="stage.json"
[[modules]]
id="logging"
interface="v1"
state_version=1
scenes=["stage"]
"#
            .to_vec(),
            "stage.json" => br#"{"version":1,"id":"stage","gameplay":"logging"}"#.to_vec(),
            _ => anyhow::bail!("unexpected source {path}"),
        })
    })
}

#[test]
fn entering_and_reloading_a_scene_keep_their_messages() -> Result<()> {
    let mut game = Session::start(project()?, 7)?;
    game.step(&Input::default())?;
    game.reload(project()?)?;
    let texts: Vec<_> = game.log().records().map(|r| &*r.message).collect();
    assert_eq!(texts, ["entered", "fixed message", "reloaded"]);
    Ok(())
}

fn allocations(prepare: impl Fn(&mut Session)) -> Result<(u64, usize)> {
    let mut game = Session::start(project()?, 7)?;
    prepare(&mut game);
    let mut cursor = 0;
    let mut play = |ticks| -> Result<()> {
        for _ in 0..ticks {
            game.step(&Input::default())?;
            // Players read the log on every frame.
            game.log().follow(&mut cursor).for_each(drop);
        }
        Ok(())
    };
    play(TICKS)?;
    let before = ALLOCATIONS.get();
    play(TICKS)?;
    let count = ALLOCATIONS.get() - before;
    Ok((count, game.log().records().len()))
}

#[test]
fn release_logging_allocates_nothing_per_frame() -> Result<()> {
    let (disabled, records) = allocations(Session::disable_script_log)?;
    assert_eq!(
        records, 1,
        "only the first scene entry, before it was disabled"
    );
    let (release, records) = allocations(|game| game.set_mode(BuildMode::Release))?;
    assert_eq!(records, 0);
    assert_eq!(release, disabled);
    let (_, records) = allocations(|_| {})?;
    assert_eq!(records, 2, "repeated messages are coalesced");
    Ok(())
}
