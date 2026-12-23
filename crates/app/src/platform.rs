//! Platform differences: the clipboard, the bundled ephemeris files, and on
//! Android the in-app chart library.

/// Text on the system clipboard.
#[cfg(not(target_os = "android"))]
pub fn read_clipboard_text() -> Result<String, String> {
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).map_err(|e| e.to_string())
}

/// A tablet: smallest screen width of at least 600 dp (set on Android at
/// start-up). Tablets use the desktop layout in either orientation; phones
/// the phone layout, in portrait.
pub static TABLET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where the app keeps files of its own (the chart browser's indexes): the
/// app's storage on Android, eframe's settings folder elsewhere.
pub fn data_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "android")]
    return crate::ANDROID_APP.get()?.internal_data_path();
    #[cfg(not(target_os = "android"))]
    eframe::storage_dir("newastro")
}

/// The Swiss Ephemeris files, built into the desktop executable so it runs
/// on its own, wherever it is copied to.
#[cfg(not(target_os = "android"))]
const EPHEMERIS: [(&str, &[u8]); 3] = [
    ("sepl_18.se1", include_bytes!("../../../ephe/sepl_18.se1")),
    ("semo_18.se1", include_bytes!("../../../ephe/semo_18.se1")),
    ("seas_18.se1", include_bytes!("../../../ephe/seas_18.se1")),
];

/// Desktop: use the ephemeris files found next to the executable (or in the
/// repository); failing that, write the built-in ones to the app's data folder
/// (once) and use those.
#[cfg(not(target_os = "android"))]
pub fn install_ephemeris() {
    let complete = |dir: &std::path::Path| EPHEMERIS.iter().all(|(name, _)| dir.join(name).is_file());
    if jyotish::ephemeris::default_ephe_path().is_some_and(|p| complete(&p)) {
        return;
    }
    let dir = data_dir().unwrap_or_else(|| std::env::temp_dir().join("newastro")).join("ephe");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for (name, bytes) in EPHEMERIS {
        let target = dir.join(name);
        if std::fs::metadata(&target).is_ok_and(|m| m.len() == bytes.len() as u64) {
            continue;
        }
        // Write then rename, so a half-written file is never used.
        let tmp = dir.join(format!("{name}.part"));
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &target);
        }
    }
    if complete(&dir) {
        jyotish::ephemeris::set_ephe_path(&dir);
    }
}

/// Dark status and navigation bar icons on a light app (Android only).
#[cfg(not(target_os = "android"))]
pub fn set_light_system_bars(_light: bool) {}

#[cfg(target_os = "android")]
pub use android::{
    ask_shared_storage, charts_dir, forward_copies, install_ephemeris, lock_orientation, read_clipboard_text,
    set_light_system_bars, shared_storage, storage_prompt_done, storage_prompt_due, StorageAccess,
};

#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;

    use jni::objects::{JObject, JString, JValue};
    use jni::JNIEnv;

    fn app() -> Option<&'static winit::platform::android::activity::AndroidApp> {
        crate::ANDROID_APP.get()
    }

    /// Run `f` with a JNI environment and the activity (a Context).
    fn with_env<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
        let app = app().ok_or("no Android activity")?;
        let vm =
            unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(|e| e.to_string())?;
        let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
        let r = f(&mut env, &activity);
        // The activity reference belongs to Android; do not delete it.
        std::mem::forget(activity);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        r.map_err(|e| e.to_string())
    }

    fn clipboard_manager<'a>(env: &mut JNIEnv<'a>, activity: &JObject) -> jni::errors::Result<JObject<'a>> {
        let name = env.new_string("clipboard")?;
        env.call_method(
            activity,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&name)],
        )?
        .l()
    }

    pub fn read_clipboard_text() -> Result<String, String> {
        with_env(|env, activity| {
            let cm = clipboard_manager(env, activity)?;
            let clip = env.call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?.l()?;
            if clip.is_null() {
                return Ok(String::new());
            }
            let item =
                env.call_method(&clip, "getItemAt", "(I)Landroid/content/ClipData$Item;", &[JValue::Int(0)])?.l()?;
            let text = env
                .call_method(
                    &item,
                    "coerceToText",
                    "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                    &[JValue::Object(activity)],
                )?
                .l()?;
            let s = env.call_method(&text, "toString", "()Ljava/lang/String;", &[])?.l()?;
            let s: String = env.get_string(&JString::from(s))?.into();
            Ok(s)
        })
    }

    fn write_clipboard_text(text: &str) -> Result<(), String> {
        with_env(|env, activity| {
            let cm = clipboard_manager(env, activity)?;
            let (label, text) = (env.new_string("NewAstro")?, env.new_string(text)?);
            let clip = env
                .call_static_method(
                    "android/content/ClipData",
                    "newPlainText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                    &[JValue::Object(&label), JValue::Object(&text)],
                )?
                .l()?;
            env.call_method(&cm, "setPrimaryClip", "(Landroid/content/ClipData;)V", &[JValue::Object(&clip)])?;
            Ok(())
        })
    }

    /// egui's "copy" requests (buttons, selected text) go to Android's clipboard.
    pub fn forward_copies(ctx: &eframe::egui::Context) {
        let texts: Vec<String> = ctx.output(|o| {
            o.commands
                .iter()
                .filter_map(|c| match c {
                    eframe::egui::OutputCommand::CopyText(t) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        });
        for t in texts {
            let _ = write_clipboard_text(&t);
        }
    }

    /// Phones (smallest screen width under 600 dp) stay in portrait, for the
    /// phone layout; tablets turn freely (following the system's rotation
    /// lock), with the desktop layout arranged for either orientation.
    pub fn lock_orientation() {
        let _ = with_env(|env, activity| {
            let res = env.call_method(activity, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
            let conf = env.call_method(&res, "getConfiguration", "()Landroid/content/res/Configuration;", &[])?.l()?;
            let smallest_dp = env.get_field(&conf, "smallestScreenWidthDp", "I")?.i()?;
            let tablet = smallest_dp >= 600;
            super::TABLET.store(tablet, std::sync::atomic::Ordering::Relaxed);
            // ActivityInfo.SCREEN_ORIENTATION_PORTRAIT, FULL_USER.
            let orientation = if tablet { 13 } else { 1 };
            env.call_method(activity, "setRequestedOrientation", "(I)V", &[JValue::Int(orientation)])?;
            Ok(())
        });
    }

    /// Dark icons in the status and navigation bars when the app is light,
    /// light icons when it is dark: the app draws behind the bars, and
    /// NativeActivity's default (light icons) is unreadable on the light
    /// theme. Through the window's insets controller (Android 11+), which
    /// does not insist on the UI thread; older versions keep light icons.
    pub fn set_light_system_bars(light: bool) {
        let _ = with_env(|env, activity| {
            if sdk_int(env)? < 30 {
                return Ok(());
            }
            let window = env.call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?.l()?;
            let controller =
                env.call_method(&window, "getInsetsController", "()Landroid/view/WindowInsetsController;", &[])?.l()?;
            if controller.is_null() {
                return Ok(());
            }
            // APPEARANCE_LIGHT_STATUS_BARS | APPEARANCE_LIGHT_NAVIGATION_BARS.
            const MASK: i32 = 8 | 16;
            let value = if light { MASK } else { 0 };
            env.call_method(&controller, "setSystemBarsAppearance", "(II)V", &[JValue::Int(value), JValue::Int(MASK)])?;
            Ok(())
        });
    }

    fn sdk_int(env: &mut JNIEnv) -> jni::errors::Result<i32> {
        env.get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?.i()
    }

    /// Whether charts can go to the shared `Documents/NewAstro` folder.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum StorageAccess {
        Allowed,
        /// The user can allow it ("All files access", or the storage
        /// permission on Android 8–9).
        Askable,
        /// Android 10: no way to reach the folder; charts stay in the app.
        Unavailable,
    }

    pub fn shared_storage() -> StorageAccess {
        with_env(|env, activity| {
            let sdk = sdk_int(env)?;
            if sdk >= 30 {
                let ok =
                    env.call_static_method("android/os/Environment", "isExternalStorageManager", "()Z", &[])?.z()?;
                Ok(if ok { StorageAccess::Allowed } else { StorageAccess::Askable })
            } else if sdk == 29 {
                Ok(StorageAccess::Unavailable)
            } else {
                let perm = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                let r = env
                    .call_method(activity, "checkSelfPermission", "(Ljava/lang/String;)I", &[JValue::Object(&perm)])?
                    .i()?;
                Ok(if r == 0 { StorageAccess::Allowed } else { StorageAccess::Askable })
            }
        })
        .unwrap_or(StorageAccess::Unavailable)
    }

    /// Open the "All files access" page for NewAstro (Android 11+), or ask
    /// for the storage permission (Android 8–9).
    pub fn ask_shared_storage() {
        let _ = with_env(|env, activity| {
            if sdk_int(env)? >= 30 {
                let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
                let pkg = env.call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
                let pkg: String = env.get_string(&JString::from(pkg))?.into();
                let uri_text = env.new_string(format!("package:{pkg}"))?;
                let uri = env
                    .call_static_method(
                        "android/net/Uri",
                        "parse",
                        "(Ljava/lang/String;)Landroid/net/Uri;",
                        &[JValue::Object(&uri_text)],
                    )?
                    .l()?;
                let intent = env.new_object(
                    "android/content/Intent",
                    "(Ljava/lang/String;Landroid/net/Uri;)V",
                    &[JValue::Object(&action), JValue::Object(&uri)],
                )?;
                env.call_method(activity, "startActivity", "(Landroid/content/Intent;)V", &[JValue::Object(&intent)])?;
            } else {
                let perm = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                let perms = env.new_object_array(1, "java/lang/String", &perm)?;
                env.call_method(
                    activity,
                    "requestPermissions",
                    "([Ljava/lang/String;I)V",
                    &[JValue::Object(&perms), JValue::Int(1)],
                )?;
            }
            Ok(())
        });
    }

    fn prompt_marker() -> Option<PathBuf> {
        Some(app()?.internal_data_path()?.join("storage_prompt_shown"))
    }

    /// Offer shared storage once, at the first start where it can be allowed.
    pub fn storage_prompt_due() -> bool {
        prompt_marker().is_some_and(|m| !m.exists()) && shared_storage() == StorageAccess::Askable
    }

    pub fn storage_prompt_done() {
        if let Some(m) = prompt_marker() {
            let _ = std::fs::write(m, "");
        }
    }

    /// `Documents/NewAstro` in shared storage.
    fn shared_dir() -> Option<PathBuf> {
        with_env(|env, _| {
            let docs =
                env.get_static_field("android/os/Environment", "DIRECTORY_DOCUMENTS", "Ljava/lang/String;")?.l()?;
            let dir = env
                .call_static_method(
                    "android/os/Environment",
                    "getExternalStoragePublicDirectory",
                    "(Ljava/lang/String;)Ljava/io/File;",
                    &[JValue::Object(&docs)],
                )?
                .l()?;
            let path = env.call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])?.l()?;
            let path: String = env.get_string(&JString::from(path))?.into();
            Ok(PathBuf::from(path).join("NewAstro"))
        })
        .ok()
    }

    /// The charts kept inside the app (before shared storage was allowed).
    fn private_charts_dir() -> Option<PathBuf> {
        Some(app()?.internal_data_path()?.join("charts"))
    }

    /// Where charts are saved: `Documents/NewAstro` once allowed (charts
    /// saved inside the app before are moved there), else the app's own
    /// storage (`<app storage>/charts`), which is removed on uninstall.
    pub fn charts_dir() -> Option<PathBuf> {
        if shared_storage() == StorageAccess::Allowed {
            if let Some(dir) = shared_dir().filter(|d| std::fs::create_dir_all(d).is_ok()) {
                move_private_charts(&dir);
                return Some(dir);
            }
        }
        let dir = private_charts_dir()?;
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    /// Move charts from the app's storage to `dir`, keeping any chart of the
    /// same name already there (the app's copy is then left in place).
    fn move_private_charts(dir: &std::path::Path) {
        let Some(old) = private_charts_dir() else { return };
        let Ok(entries) = std::fs::read_dir(&old) else { return };
        for e in entries.flatten() {
            let from = e.path();
            let Some(name) = from.file_name() else { continue };
            let to = dir.join(name);
            if !to.exists() && std::fs::copy(&from, &to).is_ok() {
                let _ = std::fs::remove_file(&from);
            }
        }
    }

    /// Copy the Swiss Ephemeris files bundled in the APK to app storage (once)
    /// and use them.
    pub fn install_ephemeris(app: &winit::platform::android::activity::AndroidApp) {
        let Some(dir) = app.internal_data_path().map(|p| p.join("ephe")) else { return };
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let assets = app.asset_manager();
        for name in ["sepl_18.se1", "semo_18.se1", "seas_18.se1"] {
            let target = dir.join(name);
            if target.exists() {
                continue;
            }
            let Ok(cname) = std::ffi::CString::new(name) else { continue };
            let Some(mut asset) = assets.open(&cname) else { continue };
            let mut data = Vec::new();
            if std::io::Read::read_to_end(&mut asset, &mut data).is_ok() {
                // Write then rename, so a half-written file is never used.
                let tmp = dir.join(format!("{name}.part"));
                if std::fs::write(&tmp, &data).is_ok() {
                    let _ = std::fs::rename(&tmp, &target);
                }
            }
        }
        jyotish::ephemeris::set_ephe_path(&dir);
    }
}
