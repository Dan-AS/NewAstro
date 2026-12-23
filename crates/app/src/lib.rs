//! NewAstro — a Vedic astrology application. The desktop executable
//! (`main.rs`) and the Android library (`android_main`) share everything here.

#[macro_use]
mod i18n;
mod app;
mod chart_index;
mod chart_view;
mod dasa_view;
mod default_place;
mod descriptions;
mod dialogs;
mod import;
mod pdf;
mod planet_info;
mod platform;
mod readings;
mod table;
mod theme;
mod tools;
mod transit_tool;
mod western_view;
mod widgets;

/// The logo (from `assets/source/NewAstro_logo.svg`), 256 px.
pub(crate) const LOGO_PNG: &[u8] = include_bytes!("../../../assets/icon/NewAstro_256.png");

/// Build the app once the window and egui are up.
fn create(
    cc: &eframe::CreationContext<'_>,
    initial: Vec<std::path::PathBuf>,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    theme::install(&cc.egui_ctx);
    // Wayland: winit reports no dropped files; egui's clipboard receives them.
    #[cfg(target_os = "linux")]
    {
        let ctx = cc.egui_ctx.clone();
        smithay_clipboard::set_file_drop_handler(move |paths| {
            app::DROPPED_FILES.lock().unwrap().extend(paths);
            ctx.request_repaint();
        });
    }
    Ok(Box::new(app::NewAstroApp::new(initial, cc.storage)))
}

/// Desktop: one window, files from the command line opened as tabs.
pub fn run_desktop() -> eframe::Result<()> {
    // Decompress the city database in the background so the first search is instant.
    std::thread::spawn(|| places::places().len());
    #[cfg(not(target_os = "android"))]
    platform::install_ephemeris();
    let initial: Vec<std::path::PathBuf> = std::env::args().skip(1).map(Into::into).collect();
    #[allow(unused_mut)]
    let mut size = [1600.0, 960.0];
    #[allow(unused_mut)]
    let mut min_size = [900.0, 600.0];
    // Development aid: `NEWASTRO_SIZE=450x900` (e.g. to try the phone layout).
    #[cfg(feature = "screenshot")]
    if let Some((w, h)) = std::env::var("NEWASTRO_SIZE").ok().and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }) {
        size = [w, h];
        min_size = [200.0, 200.0];
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("NewAstro")
            // Wayland desktops take the icon from the desktop entry with this
            // id (packaging/linux/install.sh).
            .with_app_id("newastro")
            .with_icon(std::sync::Arc::new(eframe::icon_data::from_png_bytes(LOGO_PNG).unwrap_or_default()))
            .with_inner_size(size)
            .with_min_inner_size(min_size),
        ..Default::default()
    };
    #[cfg(windows)]
    return windows_start::run(options, initial);
    #[cfg(not(windows))]
    eframe::run_native("NewAstro", options, Box::new(move |cc| create(cc, initial)))
}

/// Windows: the release build has no console, so errors are shown in a message
/// box. Direct3D 12 (wgpu) is tried first; if it fails the app starts itself
/// again with OpenGL (`NEWASTRO_RENDERER=glow` picks it directly). A winit event
/// loop can be created only once per process, hence the restart.
#[cfg(windows)]
mod windows_start {
    const VAR: &str = "NEWASTRO_RENDERER";
    const RETRIED: &str = "NEWASTRO_RENDERER_RETRY";

    fn message(text: &str) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("NewAstro")
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }

    pub fn run(mut options: eframe::NativeOptions, initial: Vec<std::path::PathBuf>) -> eframe::Result<()> {
        std::panic::set_hook(Box::new(|info| {
            let text = format!("NewAstro stopped because of an error:\n\n{info}");
            eprintln!("{text}");
            message(&text);
        }));
        let glow = std::env::var(VAR).is_ok_and(|v| v.eq_ignore_ascii_case("glow"));
        options.renderer = if glow { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu };
        let args = initial.clone();
        let result = eframe::run_native("NewAstro", options, Box::new(move |cc| super::create(cc, args)));
        let Err(err) = result else { return Ok(()) };
        eprintln!("NewAstro: {} renderer failed: {err}", if glow { "OpenGL" } else { "Direct3D" });
        if std::env::var_os(RETRIED).is_none() {
            let other = if glow { "wgpu" } else { "glow" };
            let restarted = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe).args(&initial).env(VAR, other).env(RETRIED, "1").spawn()
            });
            if restarted.is_ok() {
                return Ok(());
            }
        }
        message(&format!(
            "NewAstro could not open its window: neither Direct3D 12 nor OpenGL 2 is available.\n\n{err}\n\n\
             Updating the graphics driver usually fixes this."
        ));
        Err(err)
    }
}

/// The running Android activity, for the system bars' sizes.
#[cfg(target_os = "android")]
pub(crate) static ANDROID_APP: std::sync::OnceLock<winit::platform::android::activity::AndroidApp> =
    std::sync::OnceLock::new();

/// Space taken by the system's status bar (top) and navigation bar (bottom),
/// in points, so the app can stay clear of them. Zero on the desktop.
pub(crate) fn system_bar_insets(ctx: &eframe::egui::Context) -> (f32, f32) {
    #[cfg(target_os = "android")]
    if let Some(app) = ANDROID_APP.get() {
        // Top: the status bar's height from Android's resources (the content
        // rect's top also counts a hidden title bar). Bottom: what the
        // content rect leaves below it (the navigation / gesture bar).
        static STATUS_BAR_PX: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
        let r = app.content_rect();
        let status = *STATUS_BAR_PX.get_or_init(|| status_bar_height_px(app));
        let ppp = ctx.pixels_per_point();
        let top = status.unwrap_or(r.top).max(0) as f32 / ppp;
        let height = app.native_window().map_or(0, |w| w.height());
        let bottom = if height > 0 && r.bottom > 0 { (height - r.bottom).max(0) as f32 / ppp } else { 0.0 };
        return (top, bottom);
    }
    let _ = ctx;
    (0.0, 0.0)
}

/// `android:dimen/status_bar_height` in pixels, via JNI.
#[cfg(target_os = "android")]
fn status_bar_height_px(app: &winit::platform::android::activity::AndroidApp) -> Option<i32> {
    use jni::objects::{JObject, JValue};
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let res = env.call_method(&activity, "getResources", "()Landroid/content/res/Resources;", &[]).ok()?.l().ok()?;
    let (name, kind, pkg) =
        (env.new_string("status_bar_height").ok()?, env.new_string("dimen").ok()?, env.new_string("android").ok()?);
    let id = env
        .call_method(
            &res,
            "getIdentifier",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
            &[JValue::Object(&name), JValue::Object(&kind), JValue::Object(&pkg)],
        )
        .ok()?
        .i()
        .ok()?;
    if id == 0 {
        return None;
    }
    let px = env.call_method(&res, "getDimensionPixelSize", "(I)I", &[JValue::Int(id)]).ok()?.i().ok()?;
    // The activity reference belongs to Android; do not delete it.
    std::mem::forget(activity);
    (px > 0).then_some(px)
}

/// Android entry point, called by the native activity.
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android_app: winit::platform::android::activity::AndroidApp) {
    let _ = ANDROID_APP.set(android_app.clone());
    platform::lock_orientation();
    platform::install_ephemeris(&android_app);
    std::thread::spawn(|| places::places().len());
    // Settings are kept in the app's private storage.
    let persistence_path = android_app.internal_data_path().map(|p| p.join("settings.ron"));
    let options = eframe::NativeOptions { android_app: Some(android_app), persistence_path, ..Default::default() };
    let _ = eframe::run_native("NewAstro", options, Box::new(|cc| create(cc, Vec::new())));
}
