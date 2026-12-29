use crate::{
    DesktopSurface,
    android_tilt::Tilt,
    android_window::SystemWindow,
    native_gamepads::android::{Controllers as Devices, Motion, is_controller},
    native_system::system_dialog,
    touch,
};
use anyhow::{Context, Result};
use rgine_host::{
    native_checkpoint::SqliteStorage,
    native_failure::{Choice, NativeGame, catch},
    platform::{Display, Touch},
};
use rgine_runtime::{AudioOutput, BundlePlayer, Orientation, PointerPhase, StreamIndex, Viewport};
use serde::Deserialize;
use std::{
    ffi::CString,
    io::Read,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::android::{
        EventLoopBuilderExtAndroid,
        activity::{
            AndroidApp, InputStatus,
            input::{Axis, InputEvent, KeyAction, MotionAction, MotionEvent},
        },
    },
    window::{Window, WindowId},
};

const SAFE_AREA_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
struct Package {
    name: String,
    #[serde(default)]
    packs: rgine_runtime::PackIndex,
    #[serde(default)]
    downloads: rgine_runtime::Downloads,
    #[serde(flatten)]
    index: StreamIndex,
}

fn asset(app: &AndroidApp, name: &str, pack: Option<&rgine_runtime::PackSlice>) -> Result<Vec<u8>> {
    let name = pack
        .map(rgine_runtime::PackSlice::filename)
        .transpose()?
        .unwrap_or(name);
    let path = CString::new(format!("rgine/{name}"))?;
    let mut file = app
        .asset_manager()
        .open(&path)
        .with_context(|| format!("missing packaged asset {name}"))?;
    if let Some(slice) = pack {
        let size = file.length() as u64;
        return slice.read(file, size);
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn display(surface: &DesktopSurface, activity: &AndroidApp, window: &SystemWindow) -> Display {
    let size = surface.size();
    let insets = window.insets().map_or_else(
        || {
            let rect = activity.content_rect();
            crate::safe_area::content_insets(
                size.width,
                size.height,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
            )
        },
        |insets| crate::safe_area::fitting_insets(size.width, size.height, insets),
    );
    Display {
        viewport: Viewport {
            width: size.width.max(1),
            height: size.height.max(1),
            insets,
        },
        hud_scale: surface.hud_scale_factor(),
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if let Err(error) = run(app) {
        startup_log(&format!("Rgine Android player failed: {error:#}"));
    }
}

/// Keep failures before the activity creates a surface visible in logcat.
pub(crate) fn startup_log(message: &str) {
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            priority: i32,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> i32;
    }
    if let Ok(message) = CString::new(message.replace('\0', "�")) {
        // SAFETY: both arguments point to live, null-terminated strings.
        unsafe { __android_log_write(6, c"Rgine".as_ptr(), message.as_ptr()) };
    }
}

/// The name of a connected input device, or nothing once it is gone.
fn device_name(app: &AndroidApp, device: i32) -> Result<Option<String>> {
    use jni::{
        JavaVM, jni_sig, jni_str,
        objects::{JObject, JString},
    };
    // SAFETY: the activity and its virtual machine outlive the native thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let name = vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        let device: JObject = env
            .call_static_method(
                jni_str!("android/view/InputDevice"),
                jni_str!("getDevice"),
                jni_sig!("(I)Landroid/view/InputDevice;"),
                &[device.into()],
            )?
            .l()?;
        if device.is_null() {
            return Ok(None);
        }
        let name = env
            .call_method(
                &device,
                jni_str!("getName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let name = env.cast_local::<JString>(name)?;
        Ok(Some(name.try_to_string(env)?))
    })?;
    Ok(name)
}

/// Put text on the system clipboard through the activity.
fn copy_text(app: &AndroidApp, text: &str) -> Result<()> {
    use jni::{JavaVM, jni_sig, jni_str, objects::JObject};
    // SAFETY: the activity and its virtual machine outlive the native thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: the activity owns this global reference. It is only borrowed.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let service = env.new_string("clipboard")?;
        let manager = env
            .call_method(
                &activity,
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[(&service).into()],
            )?
            .l()?;
        let label = env.new_string("Error details")?;
        let text = env.new_string(text)?;
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[(&label).into(), (&text).into()],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[(&clip).into()],
        )?;
        Ok(())
    })?;
    Ok(())
}

/// Launch an installed mail composer after the player chooses Email.
fn open_email(app: &AndroidApp, uri: &str) -> Result<()> {
    use jni::{JavaVM, jni_sig, jni_str, objects::JObject};
    // SAFETY: the activity and its virtual machine outlive the native thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: the activity owns this global reference. It is only borrowed.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let action = env.new_string("android.intent.action.SENDTO")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[(&action).into()],
        )?;
        let text = env.new_string(uri)?;
        let address = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[(&text).into()],
            )?
            .l()?;
        env.call_method(
            &intent,
            jni_str!("setData"),
            jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
            &[(&address).into()],
        )?;
        env.call_method(
            &activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[(&intent).into()],
        )?;
        Ok(())
    })?;
    Ok(())
}

fn run(app: AndroidApp) -> Result<()> {
    let document = asset(&app, "project.json", None)?;
    let package: Package = rgine_runtime::formats::read_package(&document)?;
    let data_dir = app
        .internal_data_path()
        .context("missing Android application data path")?
        .join("rgine");
    let reader = app.clone();
    let index = package.index;
    let (packed, errors) =
        rgine_runtime::PackedFiles::open(package.packs, package.downloads, &data_dir);
    for error in errors {
        eprintln!("Download pack: {error:#}");
    }
    let packed = Arc::new(packed);
    let open = move || {
        let reader = reader.clone();
        let packed = packed.clone();
        BundlePlayer::open(&index, 42, move |hash| {
            let hash = hash.to_hex();
            let name = hash.as_str();
            let bytes = packed.read(name, |slice| asset(&reader, name, slice))?;
            Ok(bytes.into())
        })
    };
    let mut game = NativeGame::new(
        &document,
        &package.name,
        Rc::new(SqliteStorage(data_dir.clone())),
        Some(&data_dir),
        open,
    )?;
    game.host.languages = sys_locale::get_locales().collect();
    let activity = app.clone();
    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .context("start the Android NativeActivity event loop")?;
    let mut player = Player {
        activity,
        name: package.name,
        game,
        surface: None,
        audio: None,
        devices: Devices::default(),
        checked: Instant::now(),
        window: SystemWindow::default(),
        tilt: Tilt::default(),
        measured: Instant::now(),
        orientation: None,
    };
    event_loop.run_app(&mut player)?;
    player.game.finish()
}

struct Player {
    activity: AndroidApp,
    name: String,
    game: NativeGame,
    surface: Option<DesktopSurface>,
    audio: Option<AudioOutput>,
    devices: Devices,
    /// When the player last looked for disconnected controllers.
    checked: Instant,
    window: SystemWindow,
    tilt: Tilt,
    /// When the player last asked for the safe area.
    measured: Instant,
    /// The last orientation that the player asked for.
    orientation: Option<Orientation>,
}

/// The touches in one motion event, as the event loop would report them.
fn touches(motion: &MotionEvent) -> Vec<Touch> {
    let (phase, changed) = match motion.action() {
        MotionAction::Down | MotionAction::PointerDown => (PointerPhase::Down, true),
        MotionAction::Up | MotionAction::PointerUp => (PointerPhase::Up, true),
        MotionAction::Move => (PointerPhase::Move, false),
        MotionAction::Cancel => (PointerPhase::Cancel, false),
        _ => return Vec::new(),
    };
    motion
        .pointers()
        .filter(|pointer| !changed || pointer.pointer_index() == motion.pointer_index())
        .map(|pointer| Touch {
            id: pointer.pointer_id() as u64,
            phase,
            x: pointer.x(),
            y: pointer.y(),
        })
        .collect()
}

/// Android SDK key codes mapped to the same control names as the web player.
fn keyboard_key(code: u32) -> Option<(String, String)> {
    let (name, text) = match code {
        7..=16 => {
            let digit = char::from(b'0' + (code - 7) as u8);
            return Some((format!("Digit{digit}"), digit.to_string()));
        }
        29..=54 => {
            let letter = char::from(b'A' + (code - 29) as u8);
            return Some((
                format!("Key{letter}"),
                letter.to_ascii_lowercase().to_string(),
            ));
        }
        131..=142 => {
            let key = format!("F{}", code - 130);
            return Some((key.clone(), key));
        }
        144..=153 => {
            let digit = code - 144;
            return Some((format!("Numpad{digit}"), digit.to_string()));
        }
        19 => ("ArrowUp", "ArrowUp"),
        20 => ("ArrowDown", "ArrowDown"),
        21 => ("ArrowLeft", "ArrowLeft"),
        22 => ("ArrowRight", "ArrowRight"),
        59 => ("ShiftLeft", "Shift"),
        60 => ("ShiftRight", "Shift"),
        61 => ("Tab", "Tab"),
        62 => ("Space", " "),
        66 => ("Enter", "Enter"),
        111 => ("Escape", "Escape"),
        55 => ("Comma", ","),
        56 => ("Period", "."),
        57 => ("AltLeft", "Alt"),
        58 => ("AltRight", "Alt"),
        67 => ("Backspace", "Backspace"),
        68 => ("Backquote", "`"),
        69 => ("Minus", "-"),
        70 => ("Equal", "="),
        71 => ("BracketLeft", "["),
        72 => ("BracketRight", "]"),
        73 => ("Backslash", "\\"),
        74 => ("Semicolon", ";"),
        75 => ("Quote", "'"),
        76 => ("Slash", "/"),
        92 => ("PageUp", "PageUp"),
        93 => ("PageDown", "PageDown"),
        112 => ("Delete", "Delete"),
        113 => ("ControlLeft", "Control"),
        114 => ("ControlRight", "Control"),
        115 => ("CapsLock", "CapsLock"),
        117 => ("MetaLeft", "Meta"),
        118 => ("MetaRight", "Meta"),
        122 => ("Home", "Home"),
        123 => ("End", "End"),
        124 => ("Insert", "Insert"),
        154 => ("NumpadDivide", "/"),
        155 => ("NumpadMultiply", "*"),
        156 => ("NumpadSubtract", "-"),
        157 => ("NumpadAdd", "+"),
        158 => ("NumpadDecimal", "."),
        160 => ("NumpadEnter", "Enter"),
        161 => ("NumpadEqual", "="),
        _ => return None,
    };
    Some((name.to_owned(), text.to_owned()))
}

fn joystick(motion: &MotionEvent) -> Motion {
    let pointer = motion.pointer_at_index(0);
    let axis = |axis| pointer.axis_value(axis);
    Motion {
        left: [axis(Axis::X), axis(Axis::Y)],
        right: [axis(Axis::Z), axis(Axis::Rz)],
        hat: [axis(Axis::HatX), axis(Axis::HatY)],
        // Devices report a trigger under one of two names.
        triggers: [
            axis(Axis::Ltrigger).max(axis(Axis::Brake)),
            axis(Axis::Rtrigger).max(axis(Axis::Gas)),
        ],
    }
}

impl Player {
    /// Read the whole input queue. The event loop reports no joystick axes, so
    /// the player takes every event before the loop does.
    fn read_input(&mut self, loop_: &ActiveEventLoop) {
        let activity = self.activity.clone();
        let Ok(mut events) = activity.input_events_iter() else {
            return;
        };
        let name = |device| {
            device_name(&activity, device)
                .ok()
                .flatten()
                .unwrap_or_else(|| "Controller".into())
        };
        let mut touched = Vec::new();
        while events.next(|event| {
            match event {
                InputEvent::MotionEvent(motion) if is_controller(motion.source().into()) => {
                    let device = motion.device_id();
                    self.devices
                        .motion(device, || name(device), joystick(motion));
                }
                InputEvent::MotionEvent(motion) => touched.extend(touches(motion)),
                InputEvent::KeyEvent(key) if is_controller(key.source().into()) => {
                    let device = key.device_id();
                    let down = key.action() == KeyAction::Down;
                    let code = key.key_code().into();
                    self.devices.key(device, || name(device), code, down);
                }
                InputEvent::KeyEvent(key) => {
                    // Leave system keys such as Back and volume to Android.
                    let Some((code, text)) = keyboard_key(key.key_code().into()) else {
                        return InputStatus::Unhandled;
                    };
                    let down = key.action() == KeyAction::Down;
                    let repeat = key.repeat_count() > 0;
                    if self.game.failures.is_open() {
                        if down && !repeat {
                            let choice = self.game.failures.key(&code);
                            self.choose(loop_, choice);
                        }
                    } else {
                        self.game.host.key(&code, &text, down, repeat);
                    }
                }
                _ => {}
            }
            InputStatus::Handled
        }) {}
        drop(events);
        for touch in touched {
            self.touch(loop_, touch);
        }
        if self.checked.elapsed() > Duration::from_secs(1) {
            self.checked = Instant::now();
            // Keep a controller whose state could not be read.
            self.devices
                .retain(|device| !matches!(device_name(&activity, device), Ok(None)));
        }
    }

    /// The error window owns the input while it is open.
    fn touch(&mut self, loop_: &ActiveEventLoop, touch: Touch) {
        if !self.game.failures.is_open() {
            self.game.host.queue_touch(touch);
        } else if let Some(surface) = &self.surface {
            let display = display(surface, &self.activity, &self.window);
            let choice = self.game.failures.touch(display, touch);
            self.choose(loop_, choice);
        }
    }

    fn frame(&mut self) -> Result<()> {
        let surface = self.surface.as_mut().context("missing surface")?;
        let display = display(surface, &self.activity, &self.window);
        if self.game.failures.is_open() {
            return self.game.draw_window(surface, display);
        }
        let host = &mut self.game.host;
        if host.session().is_some_and(|game| !game.frame.suspended) {
            host.controls.gamepads(self.devices.poll());
        }
        if host.advance(Instant::now(), display, self.audio.as_mut())? {
            if let Some(game) = self.game.host.session() {
                let wanted = game.project.orientation(&game.frame.scene);
                if self.orientation != Some(wanted) {
                    self.orientation = Some(wanted);
                    self.window.orient(&self.activity, wanted);
                }
            }
            let host = &mut self.game.host;
            let up = if host.wants_rotation() {
                self.tilt.up()
            } else {
                self.tilt.stop();
                None
            };
            host.follow_rotation(display, up.map(|up| self.window.turn(up)));
            self.game.present(surface, display, self.audio.is_none())?;
        } else {
            self.game.present_loading(surface, display)?;
        }
        Ok(())
    }

    /// Show a failure in the error window. Play stops until it is dismissed.
    fn fail(&mut self, error: anyhow::Error) {
        self.game.host.controls.clear();
        if let Err(error) = self.game.fail(error, &mut self.surface) {
            self.stop(&error);
        }
        if let Some(surface) = &self.surface {
            surface.window().request_redraw();
        }
    }

    /// Nothing can draw the window. The next launch offers the log.
    fn stop(&self, error: &anyhow::Error) -> ! {
        self.game.show_system_dialog(error, system_dialog);
        // The run did not end normally, so keep the crash marker.
        std::process::exit(1)
    }

    fn choose(&mut self, loop_: &ActiveEventLoop, choice: Option<Choice>) {
        match choice {
            None => {}
            Some(Choice::Resume) => self.game.failures.close(),
            Some(Choice::Copy) => {
                let activity = &self.activity;
                self.game.failures.copy(|text| copy_text(activity, text));
            }
            Some(Choice::Email) => {
                let activity = &self.activity;
                self.game.failures.email(|uri| open_email(activity, uri));
            }
            Some(Choice::Quit) => loop_.exit(),
            Some(Choice::Restart) => {
                if let Some(audio) = &mut self.audio {
                    let _ = audio.clear();
                }
                if let Err(error) = catch(|| self.game.restart()) {
                    self.fail(error);
                }
            }
        }
        if let Some(surface) = &self.surface {
            surface.window().request_redraw();
        }
    }
}

impl ApplicationHandler for Player {
    fn new_events(&mut self, loop_: &ActiveEventLoop, _: StartCause) {
        self.read_input(loop_);
    }

    fn resumed(&mut self, loop_: &ActiveEventLoop) {
        if self.surface.is_some() {
            return;
        }
        let result = (|| {
            let window =
                Arc::new(loop_.create_window(Window::default_attributes().with_title(&self.name))?);
            let surface = DesktopSurface::new(window, self.game.host.tiers())?;
            self.game.started(&surface);
            self.game.failures.set_running(true);
            surface.window().request_redraw();
            self.surface = Some(surface);
            self.window.enter(&self.activity);
            self.audio = match AudioOutput::open(32) {
                Ok(audio) => Some(audio),
                Err(error) => {
                    eprintln!("Android audio output unavailable: {error}");
                    None
                }
            };
            self.game.host.resume();
            Ok::<_, anyhow::Error>(())
        })();
        if let Err(error) = result {
            self.stop(&error);
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        // The window stays open and appears when the player returns.
        if let Err(error) = catch(|| self.game.host.suspend(self.audio.as_mut())) {
            self.fail(error);
        }
        self.surface = None;
        self.audio = None;
        self.tilt.stop();
        self.game.failures.set_running(false);
    }

    fn window_event(&mut self, loop_: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self
            .surface
            .as_ref()
            .is_none_or(|surface| surface.window().id() != id)
        {
            return;
        }
        match event {
            WindowEvent::CloseRequested => loop_.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(error) = catch(|| self.frame()) {
                    if self.game.failures.is_open() {
                        self.stop(&error);
                    } else {
                        self.fail(error);
                    }
                }
            }
            WindowEvent::Focused(true) => self.window.enter(&self.activity),
            WindowEvent::Resized(_) => self.window.refresh(&self.activity),
            WindowEvent::Touch(event) => self.touch(loop_, touch(event)),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, loop_: &ActiveEventLoop) {
        if self.game.failures.is_open() {
            // The window redraws after input only.
            loop_.set_control_flow(ControlFlow::Wait);
            return;
        }
        if let Some(surface) = &self.surface {
            // Turning the device upside down moves the cutout without an event.
            if self.measured.elapsed() > SAFE_AREA_INTERVAL {
                self.measured = Instant::now();
                self.window.refresh(&self.activity);
            }
            if Instant::now() >= self.game.host.next_tick() {
                surface.window().request_redraw();
            }
            loop_.set_control_flow(ControlFlow::WaitUntil(self.game.host.next_tick()));
        }
    }
}
