//! The parts of the activity window that only its Java thread may use.

use crate::android_player::startup_log;
use jni::{JavaVM, jni_sig, jni_str, objects::JObject};
use rgine_runtime::Orientation;
use std::sync::{Arc, Mutex, PoisonError};
use winit::platform::android::activity::AndroidApp;

const SHORT_EDGE_CUTOUT_SDK: i32 = 28;
const INSETS_CONTROLLER_SDK: i32 = 30;
/// `WindowInsets.Type`: status bars, navigation bars and the caption bar.
const SYSTEM_BARS: i32 = 1 | 1 << 1 | 1 << 2;
/// `WindowInsets.Type.displayCutout()`.
const DISPLAY_CUTOUT: i32 = 1 << 7;
/// `WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE`.
const TRANSIENT_BARS: i32 = 2;
/// `View.SYSTEM_UI_FLAG_*`: hide both bars, bring them back on a swipe and
/// keep the layout behind them.
const IMMERSIVE: i32 = 0x2 | 0x4 | 0x100 | 0x200 | 0x400 | 0x1000;

#[derive(Default)]
struct Reported {
    /// Top, right, bottom and left insets in physical pixels.
    insets: Option<[i32; 4]>,
    /// `Surface.ROTATION_*`: quarters that the drawing turned from the natural
    /// side of the device.
    rotation: u8,
    failed: bool,
}

/// Hides the system bars and follows the safe area of the activity window.
#[derive(Clone, Default)]
pub(crate) struct SystemWindow(Arc<Mutex<Reported>>);

impl SystemWindow {
    /// The last safe area that Android reported.
    pub fn insets(&self) -> Option<[i32; 4]> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insets
    }

    /// The quarters clockwise that would turn the screen upright, from the
    /// direction that is up for the player in the axes of the device.
    pub fn turn(&self, [x, y]: [f32; 2]) -> u8 {
        let lock = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        crate::safe_area::upright_turn(lock.rotation, [x, y])
    }

    /// Android shows the bars again after dialogs and app switches, so call
    /// this whenever the window appears or gains focus.
    pub fn enter(&self, app: &AndroidApp) {
        let activity = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            if let Err(error) = with_decor(&activity, hide_bars) {
                startup_log(&format!("Rgine could not hide the system bars: {error}"));
            }
        }));
        self.refresh(app);
    }

    /// Turn the screen for the active scene. Android keeps the last request.
    pub fn orient(&self, app: &AndroidApp, orientation: Orientation) {
        // `ActivityInfo.SCREEN_ORIENTATION_*`: unspecified, sensorLandscape and portrait.
        let request = match orientation {
            Orientation::Dynamic => -1,
            Orientation::Landscape => 6,
            Orientation::Portrait => 1,
        };
        let activity = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            let result = with_activity(&activity, |env, activity| {
                env.call_method(
                    activity,
                    jni_str!("setRequestedOrientation"),
                    jni_sig!("(I)V"),
                    &[request.into()],
                )?;
                Ok(())
            });
            if let Err(error) = result {
                startup_log(&format!("Rgine could not set the orientation: {error}"));
            }
        }));
    }

    /// Ask for the current safe area. The answer arrives before a later frame.
    pub fn refresh(&self, app: &AndroidApp) {
        let lock = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if lock().failed {
            return;
        }
        let shared = self.0.clone();
        let activity = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            let result = with_decor(&activity, |env, window, decor| {
                Ok((read_insets(env, decor)?, read_rotation(env, window)?))
            });
            let mut reported = shared.lock().unwrap_or_else(PoisonError::into_inner);
            match result {
                Ok((insets, rotation)) => {
                    reported.insets = insets.or(reported.insets);
                    reported.rotation = rotation;
                }
                Err(error) => {
                    // Report it once. The content rectangle remains as a fallback.
                    if !reported.failed {
                        startup_log(&format!("Rgine could not read the safe area: {error}"));
                    }
                    *reported = Reported {
                        failed: true,
                        ..Default::default()
                    };
                }
            }
        }));
    }
}

fn with_activity<T>(
    app: &AndroidApp,
    action: impl FnOnce(&mut jni::Env, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    // SAFETY: the activity and its virtual machine outlive the native thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        // SAFETY: the activity owns this global reference. It is only borrowed.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        action(env, &activity)
    })
}

/// Call with the window of the activity and its outermost view.
fn with_decor<T>(
    app: &AndroidApp,
    action: impl FnOnce(&mut jni::Env, &JObject, &JObject) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    with_activity(app, |env, activity| {
        let window = env
            .call_method(
                activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let decor = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        action(env, &window, &decor)
    })
}

fn hide_bars(env: &mut jni::Env, window: &JObject, decor: &JObject) -> jni::errors::Result<()> {
    if AndroidApp::sdk_version() < INSETS_CONTROLLER_SDK {
        env.call_method(
            decor,
            jni_str!("setSystemUiVisibility"),
            jni_sig!("(I)V"),
            &[IMMERSIVE.into()],
        )?;
        return Ok(());
    }
    env.call_method(
        window,
        jni_str!("setDecorFitsSystemWindows"),
        jni_sig!("(Z)V"),
        &[false.into()],
    )?;
    let controller = env
        .call_method(
            window,
            jni_str!("getInsetsController"),
            jni_sig!("()Landroid/view/WindowInsetsController;"),
            &[],
        )?
        .l()?;
    if controller.is_null() {
        return Ok(());
    }
    env.call_method(
        &controller,
        jni_str!("setSystemBarsBehavior"),
        jni_sig!("(I)V"),
        &[TRANSIENT_BARS.into()],
    )?;
    env.call_method(
        &controller,
        jni_str!("hide"),
        jni_sig!("(I)V"),
        &[SYSTEM_BARS.into()],
    )?;
    Ok(())
}

fn read_rotation(env: &mut jni::Env, window: &JObject) -> jni::errors::Result<u8> {
    let manager = env
        .call_method(
            window,
            jni_str!("getWindowManager"),
            jni_sig!("()Landroid/view/WindowManager;"),
            &[],
        )?
        .l()?;
    let display = env
        .call_method(
            &manager,
            jni_str!("getDefaultDisplay"),
            jni_sig!("()Landroid/view/Display;"),
            &[],
        )?
        .l()?;
    let rotation = env
        .call_method(&display, jni_str!("getRotation"), jni_sig!("()I"), &[])?
        .i()?;
    Ok(rotation.rem_euclid(4) as u8)
}

/// Nothing while the window is not attached to the screen.
fn read_insets(env: &mut jni::Env, decor: &JObject) -> jni::errors::Result<Option<[i32; 4]>> {
    let sdk = AndroidApp::sdk_version();
    let insets = env
        .call_method(
            decor,
            jni_str!("getRootWindowInsets"),
            jni_sig!("()Landroid/view/WindowInsets;"),
            &[],
        )?
        .l()?;
    if insets.is_null() {
        return Ok(None);
    }
    if sdk >= INSETS_CONTROLLER_SDK {
        let safe = env
            .call_method(
                &insets,
                jni_str!("getInsets"),
                jni_sig!("(I)Landroid/graphics/Insets;"),
                &[(SYSTEM_BARS | DISPLAY_CUTOUT).into()],
            )?
            .l()?;
        let mut side = |name| env.get_field(&safe, name, jni_sig!("I"))?.i();
        return Ok(Some([
            side(jni_str!("top"))?,
            side(jni_str!("right"))?,
            side(jni_str!("bottom"))?,
            side(jni_str!("left"))?,
        ]));
    }
    let mut side =
        |object: &JObject, name| env.call_method(object, name, jni_sig!("()I"), &[])?.i();
    let bars = [
        side(&insets, jni_str!("getSystemWindowInsetTop"))?,
        side(&insets, jni_str!("getSystemWindowInsetRight"))?,
        side(&insets, jni_str!("getSystemWindowInsetBottom"))?,
        side(&insets, jni_str!("getSystemWindowInsetLeft"))?,
    ];
    if sdk < SHORT_EDGE_CUTOUT_SDK {
        return Ok(Some(bars));
    }
    let cutout = env
        .call_method(
            &insets,
            jni_str!("getDisplayCutout"),
            jni_sig!("()Landroid/view/DisplayCutout;"),
            &[],
        )?
        .l()?;
    if cutout.is_null() {
        return Ok(Some(bars));
    }
    let mut side = |name| env.call_method(&cutout, name, jni_sig!("()I"), &[])?.i();
    Ok(Some([
        bars[0].max(side(jni_str!("getSafeInsetTop"))?),
        bars[1].max(side(jni_str!("getSafeInsetRight"))?),
        bars[2].max(side(jni_str!("getSafeInsetBottom"))?),
        bars[3].max(side(jni_str!("getSafeInsetLeft"))?),
    ]))
}
