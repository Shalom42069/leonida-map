//! Android glue for `android.app.NativeActivity`: no Java, no helper crate.
//!
//! The activity's callbacks arrive on the main thread and are forwarded as plain messages
//! to one render thread, which owns the EGL context and the whole `App`. The render thread
//! sleeps in `recv` whenever nothing moves, so an idle map costs no battery.

use std::ffi::{c_int, c_void, CStr};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ndk_sys::*;

use crate::app::{App, Platform};
use crate::draw::{Draw, Font};
use crate::gl::{Egl, Renderer};

/// A pointer the framework lets us use from another thread.
struct Shared<T>(*mut T);
unsafe impl<T> Send for Shared<T> {}

enum Event {
    Window(Shared<ANativeWindow>),
    /// The window is going away; answer once the surface is released.
    WindowGone(SyncSender<()>),
    /// Top and bottom edge of the area not covered by system bars, in window px.
    ContentRect(i32, i32),
    /// Fingers on the screen after the event, and when it happened (seconds).
    Touch(Vec<(f32, f32)>, f64),
    TouchCancel,
    Back,
    Redraw,
    Pause,
    Destroy,
}

/// Main-thread state, kept in `ANativeActivity::instance`.
struct Glue {
    events: Sender<Event>,
    thread: Option<JoinHandle<()>>,
    queue: *mut AInputQueue,
    epoch: Instant,
}

/// What the render thread needs from the activity.
struct Host {
    activity: Shared<ANativeActivity>,
    assets: Shared<AAssetManager>,
    platform: Option<Platform>,
    epoch: Instant,
}

fn log(text: &str) {
    let text = std::ffi::CString::new(text.replace('\0', " ")).unwrap_or_default();
    unsafe { __android_log_write(android_LogPriority::ANDROID_LOG_ERROR.0 as c_int, c"LeonidaB".as_ptr(), text.as_ptr()) };
}

#[link(name = "log")]
extern "C" {}

unsafe fn glue<'a>(activity: *mut ANativeActivity) -> &'a mut Glue {
    &mut *(*activity).instance.cast()
}

unsafe fn send(activity: *mut ANativeActivity, event: Event) {
    let _ = glue(activity).events.send(event);
}

/// Entry point the framework looks up in the library named by `android.app.lib_name`.
///
/// # Safety
/// Called by `NativeActivity` on the main thread with a valid activity.
#[no_mangle]
pub unsafe extern "C" fn ANativeActivity_onCreate(activity: *mut ANativeActivity, _saved: *mut c_void, _saved_size: usize) {
    std::panic::set_hook(Box::new(|panic| log(&panic.to_string())));

    let config = AConfiguration_new();
    AConfiguration_fromAssetManager(config, (*activity).assetManager);
    let dpi = AConfiguration_getDensity(config);
    let mut language = [0; 2];
    AConfiguration_getLanguage(config, language.as_mut_ptr());
    AConfiguration_delete(config);

    let path = |p: *const std::ffi::c_char| (!p.is_null()).then(|| PathBuf::from(CStr::from_ptr(p).to_string_lossy().into_owned()));
    let data_dir = path((*activity).internalDataPath).unwrap_or_default();
    let platform = Platform {
        backup_dir: path((*activity).externalDataPath).unwrap_or_else(|| data_dir.clone()),
        data_dir,
        device_lang: (language.map(|c| c as u8) == *b"de") as usize,
        // The density is a dpi value, or a marker (0, 0xfffe, 0xffff) when the device reports none.
        scale: if (100..1000).contains(&dpi) { dpi as f32 / 160.0 } else { 3.0 },
    };

    let (events, receiver) = mpsc::channel();
    let epoch = Instant::now();
    let host = Host { activity: Shared(activity), assets: Shared((*activity).assetManager), platform: Some(platform), epoch };
    let thread = std::thread::spawn(move || run(host, receiver));
    (*activity).instance = Box::into_raw(Box::new(Glue { events, thread: Some(thread), queue: std::ptr::null_mut(), epoch })).cast();

    let callbacks = &mut *(*activity).callbacks;
    callbacks.onNativeWindowCreated = Some(on_window_created);
    callbacks.onNativeWindowDestroyed = Some(on_window_destroyed);
    callbacks.onNativeWindowResized = Some(on_window_changed);
    callbacks.onNativeWindowRedrawNeeded = Some(on_window_changed);
    callbacks.onContentRectChanged = Some(on_content_rect);
    callbacks.onInputQueueCreated = Some(on_input_queue_created);
    callbacks.onInputQueueDestroyed = Some(on_input_queue_destroyed);
    callbacks.onPause = Some(on_pause);
    callbacks.onDestroy = Some(on_destroy);
}

unsafe extern "C" fn on_window_created(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
    send(activity, Event::Window(Shared(window)));
}

unsafe extern "C" fn on_window_destroyed(activity: *mut ANativeActivity, _window: *mut ANativeWindow) {
    // The window must not be touched after this returns, so wait for the render thread to let go.
    let (done, released) = mpsc::sync_channel(0);
    send(activity, Event::WindowGone(done));
    let _ = released.recv();
}

unsafe extern "C" fn on_window_changed(activity: *mut ANativeActivity, _window: *mut ANativeWindow) {
    send(activity, Event::Redraw);
}

unsafe extern "C" fn on_content_rect(activity: *mut ANativeActivity, rect: *const ARect) {
    send(activity, Event::ContentRect((*rect).top, (*rect).bottom));
}

unsafe extern "C" fn on_pause(activity: *mut ANativeActivity) {
    send(activity, Event::Pause);
}

unsafe extern "C" fn on_destroy(activity: *mut ANativeActivity) {
    let mut glue: Box<Glue> = Box::from_raw((*activity).instance.cast());
    let _ = glue.events.send(Event::Destroy);
    if let Some(thread) = glue.thread.take() {
        let _ = thread.join();
    }
}

unsafe extern "C" fn on_input_queue_created(activity: *mut ANativeActivity, queue: *mut AInputQueue) {
    let glue = glue(activity);
    glue.queue = queue;
    // Input is read on the main thread's own looper and forwarded; no second looper needed.
    AInputQueue_attachLooper(queue, ALooper_forThread(), 1, Some(on_input), (glue as *mut Glue).cast());
}

unsafe extern "C" fn on_input_queue_destroyed(activity: *mut ANativeActivity, queue: *mut AInputQueue) {
    AInputQueue_detachLooper(queue);
    glue(activity).queue = std::ptr::null_mut();
}

unsafe extern "C" fn on_input(_fd: c_int, _events: c_int, data: *mut c_void) -> c_int {
    let glue: &mut Glue = &mut *data.cast();
    let mut event = std::ptr::null_mut();
    while !glue.queue.is_null() && AInputQueue_getEvent(glue.queue, &mut event) >= 0 {
        if AInputQueue_preDispatchEvent(glue.queue, event) != 0 {
            continue;
        }
        let handled = translate(glue, event);
        AInputQueue_finishEvent(glue.queue, event, handled as c_int);
    }
    1 // keep the callback registered
}

/// Forwards touches and the back key; returns whether the event was consumed.
unsafe fn translate(glue: &Glue, event: *const AInputEvent) -> bool {
    let kind = AInputEvent_getType(event) as u32;
    if kind == AINPUT_EVENT_TYPE_MOTION {
        let action = AMotionEvent_getAction(event) as u32;
        let (phase, lifted) = (action & AMOTION_EVENT_ACTION_MASK, ((action & AMOTION_EVENT_ACTION_POINTER_INDEX_MASK) >> 8) as usize);
        let message = if phase == AMOTION_EVENT_ACTION_CANCEL {
            Event::TouchCancel
        } else {
            // A lifting finger is still listed in its own event; the app wants who remains.
            let lifting = phase == AMOTION_EVENT_ACTION_UP || phase == AMOTION_EVENT_ACTION_POINTER_UP;
            let fingers = (0..AMotionEvent_getPointerCount(event)).filter(|i| !(lifting && *i == lifted));
            Event::Touch(fingers.map(|i| (AMotionEvent_getX(event, i), AMotionEvent_getY(event, i))).collect(), glue.epoch.elapsed().as_secs_f64())
        };
        let _ = glue.events.send(message);
        return true;
    }
    if kind == AINPUT_EVENT_TYPE_KEY && AKeyEvent_getKeyCode(event) as u32 == AKEYCODE_BACK {
        if AKeyEvent_getAction(event) as u32 == AKEY_EVENT_ACTION_UP {
            let _ = glue.events.send(Event::Back);
        }
        return true;
    }
    false
}

/// Reads the basemap from the APK's assets and uploads it together with the glyph atlas.
unsafe fn load_renderer(host: &Host, font: &Font) -> Result<Renderer, String> {
    let asset = AAssetManager_open(host.assets.0, c"map.bin".as_ptr(), AASSET_MODE_BUFFER as c_int);
    if asset.is_null() {
        return Err("asset map.bin is missing".into());
    }
    let bytes = std::slice::from_raw_parts(AAsset_getBuffer(asset).cast::<u8>(), AAsset_getLength(asset) as usize);
    let renderer = Renderer::new(bytes, font);
    AAsset_close(asset);
    renderer
}

/// The render thread: one loop of "wait for something to do, apply it, draw one frame".
fn run(mut host: Host, events: Receiver<Event>) {
    let give_up = |host: &Host, why: String| {
        log(&why);
        unsafe { ANativeActivity_finish(host.activity.0) };
    };
    let font = Font::load();
    let mut egl = match Egl::new() {
        Ok(egl) => egl,
        Err(why) => return give_up(&host, why),
    };
    let mut renderer: Option<Renderer> = None;
    let mut app: Option<App> = None;
    let mut content = (0, i32::MAX);
    let mut animating = false;

    loop {
        let mut pending = Vec::new();
        if !(animating && egl.has_surface()) {
            let now = host.epoch.elapsed().as_secs_f64();
            let wake = app.as_ref().and_then(App::wake_at).map(|at| Duration::from_secs_f64((at - now).max(0.0)));
            let first = match wake {
                Some(timeout) => events.recv_timeout(timeout),
                None => events.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match first {
                Ok(event) => pending.push(event),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        pending.extend(events.try_iter());

        for event in pending {
            match (event, &mut app) {
                (Event::Window(window), _) => {
                    let ready = egl.attach_window(window.0.cast()).and_then(|_| match renderer {
                        Some(_) => Ok(()),
                        None => unsafe { load_renderer(&host, &font) }.map(|r| renderer = Some(r)),
                    });
                    if let Err(why) = ready {
                        return give_up(&host, why);
                    }
                }
                (Event::WindowGone(done), _) => {
                    egl.detach();
                    let _ = done.send(());
                }
                (Event::ContentRect(top, bottom), _) => content = (top, bottom),
                (Event::Destroy, _) => return,
                (Event::Touch(points, time), Some(app)) => app.touch(&points, time),
                (Event::TouchCancel, Some(app)) => app.cancel_touch(),
                (Event::Pause, Some(app)) => app.pause(),
                (Event::Back, app) => {
                    if !app.as_mut().is_some_and(|app| app.back()) {
                        unsafe { ANativeActivity_finish(host.activity.0) };
                    }
                }
                (Event::Redraw | Event::Touch(..) | Event::TouchCancel | Event::Pause, _) => {}
            }
        }

        let (Some(renderer), true) = (&renderer, egl.has_surface()) else { continue };
        let size = egl.size();
        let size_px = (size.0 as f32, size.1 as f32);
        let app = match &mut app {
            Some(app) => app,
            None => app.insert(App::new(host.platform.take().expect("platform is consumed once"), size_px)),
        };
        app.resize(size_px, (content.0.max(0) as f32, (size.1 - content.1).max(0) as f32));
        let now = host.epoch.elapsed().as_secs_f64();
        app.tick(now);
        let mut draw = Draw::new(&font);
        animating = app.frame(&mut draw, now);
        renderer.render(size, &app.camera, &draw);
        egl.swap();
    }
}
