//! Reproductores compatibles publican cambios en DistributedNotificationCenter.
use isla_core::IslandEvent;
use std::{
    ffi::{CStr, c_char, c_void},
    sync::OnceLock,
};
use tauri::AppHandle;

#[repr(C)]
struct Obj(c_void);
#[repr(C)]
#[derive(Clone, Copy)]
struct Sel(*const c_void);
static APP: OnceLock<AppHandle> = OnceLock::new();
#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut Obj;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_allocateClassPair(superclass: *mut Obj, name: *const c_char, extra: usize) -> *mut Obj;
    fn objc_registerClassPair(class: *mut Obj);
    fn class_addMethod(
        class: *mut Obj,
        selector: Sel,
        implementation: extern "C" fn(*mut Obj, Sel, *mut Obj),
        types: *const c_char,
    ) -> bool;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}
fn selector(name: &'static CStr) -> Sel {
    unsafe { sel_registerName(name.as_ptr()) }
}
unsafe fn send0(object: *mut Obj, sel: Sel) -> *mut Obj {
    let f: unsafe extern "C" fn(*mut Obj, Sel) -> *mut Obj =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    unsafe { f(object, sel) }
}
unsafe fn send_cstr(object: *mut Obj, sel: Sel) -> *const c_char {
    let f: unsafe extern "C" fn(*mut Obj, Sel) -> *const c_char =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    unsafe { f(object, sel) }
}
unsafe fn send_f64(object: *mut Obj, sel: Sel) -> f64 {
    let f: unsafe extern "C" fn(*mut Obj, Sel) -> f64 =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    unsafe { f(object, sel) }
}
unsafe fn send_string(object: *mut Obj, sel: Sel, value: *mut Obj) -> *mut Obj {
    let f: unsafe extern "C" fn(*mut Obj, Sel, *mut Obj) -> *mut Obj =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    unsafe { f(object, sel, value) }
}
unsafe fn send_add(center: *mut Obj, sel: Sel, observer: *mut Obj, callback: Sel, name: *mut Obj) {
    let f: unsafe extern "C" fn(*mut Obj, Sel, *mut Obj, Sel, *mut Obj, *mut Obj) =
        unsafe { std::mem::transmute(objc_msgSend as *const ()) };
    unsafe { f(center, sel, observer, callback, name, std::ptr::null_mut()) }
}
pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    unsafe {
        let superclass = objc_getClass(c"NSObject".as_ptr());
        let class = objc_allocateClassPair(superclass, c"IslaMediaObserver".as_ptr(), 0);
        if class.is_null() {
            return;
        }
        let callback = selector(c"notification:");
        class_addMethod(class, callback, received, c"v@:@".as_ptr());
        objc_registerClassPair(class);
        let instance = send0(class, selector(c"new"));
        let center_class = objc_getClass(c"NSDistributedNotificationCenter".as_ptr());
        let center = send0(center_class, selector(c"defaultCenter"));
        let string_class = objc_getClass(c"NSString".as_ptr());
        let make_string = selector(c"stringWithUTF8String:");
        let add = selector(c"addObserver:selector:name:object:");
        for event in [
            c"com.apple.Music.playerInfo",
            c"com.spotify.client.PlaybackStateChanged",
        ] {
            let name = send_string(string_class, make_string, event.as_ptr().cast_mut().cast());
            send_add(center, add, instance, callback, name);
        }
    }
}
extern "C" fn received(_: *mut Obj, _: Sel, notification: *mut Obj) {
    let pool = unsafe { objc_autoreleasePoolPush() };
    received_inner(notification);
    unsafe { objc_autoreleasePoolPop(pool) };
}
fn received_inner(notification: *mut Obj) {
    if notification.is_null() {
        return;
    }
    unsafe {
        let name = send0(notification, selector(c"name"));
        let utf8 = send_cstr(name, selector(c"UTF8String"));
        if utf8.is_null() {
            return;
        }
        let text = CStr::from_ptr(utf8);
        let spotify = text.to_bytes().starts_with(b"com.spotify");
        let info = send0(notification, selector(c"userInfo"));
        // Se leen los campos compartidos por Music y Spotify; si falta el título, se usa un texto genérico.
        let title =
            dictionary_string(info, c"Name").unwrap_or_else(|| "Reproducción actualizada".into());
        let artist = dictionary_string(info, c"Artist");
        let state = dictionary_string(info, c"Player State").unwrap_or_default();
        let playing = state.eq_ignore_ascii_case("playing");
        let duration_key = if spotify { c"Duration" } else { c"Total Time" };
        let position_key = if spotify {
            c"Playback Position"
        } else {
            c"Elapsed Time"
        };
        let duration_ms = dictionary_number(info, duration_key).max(0.0) as u64;
        let position_ms = dictionary_number(info, position_key).max(0.0) as u64;
        if let Some(app) = APP.get() {
            crate::ingest(
                app,
                IslandEvent::Media {
                    app: if spotify { "Spotify" } else { "Música" }.into(),
                    title,
                    artist,
                    playing,
                    position_ms,
                    duration_ms,
                },
            );
        }
    }
}
unsafe fn dictionary_string(dictionary: *mut Obj, key: &CStr) -> Option<String> {
    if dictionary.is_null() {
        return None;
    }
    let strings = unsafe { objc_getClass(c"NSString".as_ptr()) };
    let key = unsafe {
        send_string(
            strings,
            selector(c"stringWithUTF8String:"),
            key.as_ptr().cast_mut().cast(),
        )
    };
    let value = unsafe { send_string(dictionary, selector(c"objectForKey:"), key) };
    if value.is_null() {
        return None;
    }
    let text = unsafe { send_cstr(value, selector(c"UTF8String")) };
    if text.is_null() {
        None
    } else {
        Some(
            unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned(),
        )
    }
}
unsafe fn dictionary_number(dictionary: *mut Obj, key: &CStr) -> f64 {
    if dictionary.is_null() {
        return 0.0;
    }
    let strings = unsafe { objc_getClass(c"NSString".as_ptr()) };
    let key = unsafe {
        send_string(
            strings,
            selector(c"stringWithUTF8String:"),
            key.as_ptr().cast_mut().cast(),
        )
    };
    let value = unsafe { send_string(dictionary, selector(c"objectForKey:"), key) };
    if value.is_null() {
        0.0
    } else {
        unsafe { send_f64(value, selector(c"doubleValue")) }
    }
}
