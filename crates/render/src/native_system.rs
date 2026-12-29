//! Desktop and mobile tools that the players use outside the engine window.
#[cfg(not(target_os = "android"))]
use anyhow::Result;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
use std::io::Write;

/// Hand a report draft to the user's mail application. It never sends itself.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn open_email(uri: &str) -> Result<()> {
    let command = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    anyhow::ensure!(
        std::process::Command::new(command)
            .arg(uri)
            .status()?
            .success(),
        "no email application accepted the report"
    );
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn open_email(uri: &str) -> Result<()> {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: *mut core::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> *mut core::ffi::c_void;
    }
    let uri: Vec<u16> = uri.encode_utf16().chain([0]).collect();
    // SAFETY: the null-terminated URI lives through the ShellExecuteW call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    anyhow::ensure!(
        result as usize > 32,
        "no email application accepted the report"
    );
    Ok(())
}

/// The quarters clockwise that would turn a screen of this shape upright for the
/// player, or nothing while the device lies flat.
#[cfg(target_os = "ios")]
pub fn turn(wide: bool) -> Option<u8> {
    use objc2_ui_kit::{UIDevice, UIDeviceOrientation};
    let marker = objc2_foundation::MainThreadMarker::new()?;
    // SAFETY: these calls only read the device on the main thread.
    let held = unsafe {
        let device = UIDevice::currentDevice(marker);
        if !device.isGeneratingDeviceOrientationNotifications() {
            device.beginGeneratingDeviceOrientationNotifications();
        }
        device.orientation()
    };
    match held {
        UIDeviceOrientation::Portrait | UIDeviceOrientation::PortraitUpsideDown => {
            Some(if wide { 3 } else { 0 })
        }
        UIDeviceOrientation::LandscapeLeft | UIDeviceOrientation::LandscapeRight => {
            Some(if wide { 0 } else { 1 })
        }
        _ => None,
    }
}

#[cfg(target_os = "ios")]
#[allow(deprecated)] // This UIKit call returns whether the email URL could be opened.
pub fn open_email(uri: &str) -> Result<()> {
    let marker = objc2_foundation::MainThreadMarker::new()
        .ok_or_else(|| anyhow::anyhow!("email can only open on the main thread"))?;
    let url = unsafe {
        objc2_foundation::NSURL::URLWithString(&objc2_foundation::NSString::from_str(uri))
    }
    .ok_or_else(|| anyhow::anyhow!("invalid email draft URL"))?;
    let app = objc2_ui_kit::UIApplication::sharedApplication(marker);
    // SAFETY: UIKit receives a valid NSURL on its main thread.
    anyhow::ensure!(
        unsafe { app.openURL(&url) },
        "no email application accepted the report"
    );
    Ok(())
}

/// Show text without the engine renderer. The log already has the error, so
/// a system without a dialog tool only loses the window.
pub fn system_dialog(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    #[cfg(target_os = "macos")]
    let shown = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display dialog (item 2 of argv) with title (item 1 of argv) buttons {\"Close\"} default button 1 with icon stop",
            "-e",
            "end run",
            title,
            text,
        ])
        .stdout(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    #[cfg(target_os = "linux")]
    let shown = [
        (
            "zenity",
            vec!["--error", "--no-markup", "--title", title, "--text", text],
        ),
        ("kdialog", vec!["--title", title, "--error", text]),
        ("xmessage", vec!["-center", text]),
    ]
    .into_iter()
    .any(|(tool, args)| std::process::Command::new(tool).args(args).status().is_ok());
    #[cfg(target_os = "windows")]
    let shown = {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                window: *mut core::ffi::c_void,
                text: *const u16,
                title: *const u16,
                kind: u32,
            ) -> i32;
        }
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
        let (text, title) = (wide(text), wide(title));
        // SAFETY: both strings end in zero and outlive the call. 0x10 is MB_ICONERROR.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) != 0 }
    };
    // Mobile systems have no blocking dialog. The next launch offers the log.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    let shown = false;
    if !shown {
        eprintln!("No system dialog is available");
    }
}

/// Put text on the clipboard with the tools of a desktop system.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub fn copy_text(text: &str) -> Result<()> {
    use std::process::{Command, Stdio};
    #[cfg(target_os = "macos")]
    let tools: &[&[&str]] = &[&["pbcopy"]];
    #[cfg(target_os = "linux")]
    let tools: &[&[&str]] = &[
        &["wl-copy"],
        &["xclip", "-selection", "clipboard"],
        &["xsel", "--clipboard", "--input"],
    ];
    #[cfg(target_os = "windows")]
    let tools: &[&[&str]] = &[&["clip"]];
    // clip.exe reads other encodings only with a byte order mark.
    let bytes: Vec<u8> = if cfg!(target_os = "windows") {
        let units = [0xfeff].into_iter().chain(text.encode_utf16());
        units.flat_map(u16::to_le_bytes).collect()
    } else {
        text.into()
    };
    for tool in tools {
        let mut command = Command::new(tool[0]);
        // Finder starts apps without a locale, and pbcopy then garbles accents.
        #[cfg(target_os = "macos")]
        command.env("LC_ALL", "en_US.UTF-8");
        let child = command
            .args(&tool[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { continue };
        let written = child
            .stdin
            .take()
            .ok_or_else(|| anyhow::anyhow!("missing clipboard input"))?
            .write_all(&bytes);
        if written.is_ok() && child.wait()?.success() {
            return Ok(());
        }
    }
    anyhow::bail!("no clipboard tool accepted the text")
}

#[cfg(target_os = "ios")]
pub fn copy_text(text: &str) -> Result<()> {
    // SAFETY: the player calls this from the main thread, which owns UIKit.
    unsafe {
        let board = objc2_ui_kit::UIPasteboard::generalPasteboard();
        board.setString(Some(&objc2_foundation::NSString::from_str(text)));
    }
    Ok(())
}
