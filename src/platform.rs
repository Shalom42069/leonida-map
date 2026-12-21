//! The few things that differ between Android and a development machine:
//! bundled assets, the data directory, device language, screen insets and outgoing intents.

use std::path::PathBuf;

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(not(target_os = "android"))]
pub use desktop::*;

#[cfg(target_os = "android")]
mod android {
    use super::PathBuf;
    use android_activity::AndroidApp;
    use jni::{
        Env, JavaVM, jni_sig, jni_str,
        objects::{JObject, JString, JValue},
    };
    use std::{ffi::CString, io::Read, sync::OnceLock};

    static APP: OnceLock<AndroidApp> = OnceLock::new();

    pub fn init(app: AndroidApp) {
        let _ = APP.set(app);
    }

    fn app() -> &'static AndroidApp {
        APP.get().expect("platform::init runs first")
    }

    pub fn asset(name: &str) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut asset = app().asset_manager().open(&CString::new(name).ok()?)?;
        asset.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    pub fn data_dir() -> PathBuf {
        app().internal_data_path().unwrap_or_default()
    }

    pub fn german() -> bool {
        app().config().language().is_some_and(|l| l.starts_with("de"))
    }

    /// Height in pixels covered by system bars at the top and bottom of the window.
    pub fn insets() -> (f32, f32) {
        let (content, window) = (app().content_rect(), app().native_window());
        let height = window.map_or(content.bottom, |w| w.height());
        (content.top as f32, (height - content.bottom).max(0) as f32)
    }

    /// Runs `call` with a JNI environment and the activity object. A Java exception is cleared
    /// and turns into `None`, because a pending exception would abort the next JNI call.
    fn java<T>(call: impl FnOnce(&mut Env, &JObject) -> jni::errors::Result<T>) -> Option<T> {
        // SAFETY: both pointers come from the running NativeActivity and outlive this call.
        let vm = unsafe { JavaVM::from_raw(app().vm_as_ptr().cast()) };
        vm.attach_current_thread(|env| -> jni::errors::Result<Option<T>> {
            let activity = unsafe { JObject::from_raw(env, app().activity_as_ptr().cast()) };
            let result = call(env, &activity);
            if result.is_err() {
                env.exception_clear();
            }
            Ok(result.ok())
        })
        .ok()
        .flatten()
    }

    /// Starts an activity for `action` with either a URL to view or a text to send.
    fn start(action: &str, url: Option<&str>, text: Option<&str>) {
        java(|env, activity| {
            let action = env.new_string(action)?;
            let intent = env.new_object(
                jni_str!("android/content/Intent"),
                jni_sig!((action: java.lang.String) -> void),
                &[JValue::Object(&action)],
            )?;
            if let Some(url) = url {
                let url = env.new_string(url)?;
                let uri = env
                    .call_static_method(
                        jni_str!("android/net/Uri"),
                        jni_str!("parse"),
                        jni_sig!((uri: java.lang.String) -> android.net.Uri),
                        &[JValue::Object(&url)],
                    )?
                    .l()?;
                env.call_method(
                    &intent,
                    jni_str!("setData"),
                    jni_sig!((data: android.net.Uri) -> android.content.Intent),
                    &[JValue::Object(&uri)],
                )?;
            }
            if let Some(text) = text {
                let mime = env.new_string("text/plain")?;
                let key = env.new_string("android.intent.extra.TEXT")?;
                let text = env.new_string(text)?;
                env.call_method(
                    &intent,
                    jni_str!("setType"),
                    jni_sig!((mime: java.lang.String) -> android.content.Intent),
                    &[JValue::Object(&mime)],
                )?;
                env.call_method(
                    &intent,
                    jni_str!("putExtra"),
                    jni_sig!((key: java.lang.String, value: java.lang.String) -> android.content.Intent),
                    &[JValue::Object(&key), JValue::Object(&text)],
                )?;
            }
            env.call_method(
                activity,
                jni_str!("startActivity"),
                jni_sig!((intent: android.content.Intent) -> void),
                &[JValue::Object(&intent)],
            )?;
            Ok(())
        });
    }

    pub fn open_url(url: &str) {
        start("android.intent.action.VIEW", Some(url), None);
    }

    pub fn share(text: &str) {
        start("android.intent.action.SEND", None, Some(text));
    }

    /// Text on the system clipboard, if any.
    pub fn clipboard() -> Option<String> {
        java(|env, activity| {
            let service = env.new_string("clipboard")?;
            let manager = env
                .call_method(
                    activity,
                    jni_str!("getSystemService"),
                    jni_sig!((name: java.lang.String) -> java.lang.Object),
                    &[JValue::Object(&service)],
                )?
                .l()?;
            let clip = env
                .call_method(&manager, jni_str!("getPrimaryClip"), jni_sig!(() -> android.content.ClipData), &[])?
                .l()?;
            let item = env
                .call_method(
                    &clip,
                    jni_str!("getItemAt"),
                    jni_sig!("(I)Landroid/content/ClipData$Item;"),
                    &[JValue::Int(0)],
                )?
                .l()?;
            let text = env
                .call_method(&item, jni_str!("getText"), jni_sig!(() -> java.lang.CharSequence), &[])?
                .l()?;
            let text = env
                .call_method(&text, jni_str!("toString"), jni_sig!(() -> java.lang.String), &[])?
                .l()?;
            Ok(env.cast_local::<JString>(text)?.to_string())
        })
    }
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use super::PathBuf;

    pub fn asset(name: &str) -> Option<Vec<u8>> {
        std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join(name)).ok()
    }

    pub fn data_dir() -> PathBuf {
        std::env::temp_dir()
    }

    pub fn german() -> bool {
        true
    }

    pub fn insets() -> (f32, f32) {
        (0.0, 0.0)
    }

    pub fn open_url(_url: &str) {}

    pub fn clipboard() -> Option<String> {
        None
    }

    pub fn share(_text: &str) {}
}
