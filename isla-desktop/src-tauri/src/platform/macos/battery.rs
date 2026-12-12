//! Cambios de alimentación mediante IOPowerSources, sin consultas periódicas.
use isla_core::{IslandEvent, SystemKind};
use std::ffi::{CStr, c_void};
use tauri::AppHandle;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSCopyPowerSourcesList(info: *const c_void) -> *const CfArray;
    fn IOPSGetPowerSourceDescription(
        info: *const c_void,
        source: *const c_void,
    ) -> *const CfDictionary;
    fn IOPSNotificationCreateRunLoopSource(
        callback: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> *const c_void;
}
#[repr(C)]
struct CfArray(c_void);
#[repr(C)]
struct CfDictionary(c_void);
#[repr(C)]
struct CfString(c_void);
#[repr(C)]
struct CfNumber(c_void);
#[repr(C)]
struct CfBoolean(c_void);
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: *const CfArray) -> isize;
    fn CFArrayGetValueAtIndex(array: *const CfArray, index: isize) -> *const c_void;
    fn CFDictionaryGetValue(dictionary: *const CfDictionary, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: *const CfNumber, kind: i32, value: *mut i32) -> bool;
    fn CFBooleanGetValue(value: *const CfBoolean) -> bool;
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        value: *const i8,
        encoding: u32,
    ) -> *const CfString;
    fn CFRelease(value: *const c_void);
}
pub(super) fn start(app: &AppHandle) {
    // IOPowerSources publica cambios en el run loop; se lee también el estado inicial.
    BATTERY_APP.set(app.clone()).ok();
    let source = unsafe { IOPSNotificationCreateRunLoopSource(changed, std::ptr::null_mut()) };
    if !source.is_null() {
        super::runloop::add_source(source);
        unsafe { CFRelease(source.cast()) };
        changed(std::ptr::null_mut());
    }
}

static BATTERY_APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
extern "C" fn changed(_: *mut c_void) {
    let info = unsafe { IOPSCopyPowerSourcesInfo() };
    if info.is_null() {
        return;
    }
    let sources = unsafe { IOPSCopyPowerSourcesList(info) };
    let current_key = key(c"Current Capacity");
    let maximum_key = key(c"Max Capacity");
    let charging_key = key(c"Is Charging");
    let mut percent = None;
    let mut charging = false;
    if !sources.is_null() {
        // Se usa el primer origen de alimentación para no mezclar valores de varias baterías o UPS.
        for index in 0..unsafe { CFArrayGetCount(sources) } {
            let source = unsafe { CFArrayGetValueAtIndex(sources, index) };
            let description = unsafe { IOPSGetPowerSourceDescription(info, source) };
            if description.is_null() {
                continue;
            }
            let current = number(description, current_key);
            let maximum = number(description, maximum_key);
            if let (Some(current), Some(maximum)) = (current, maximum) {
                if maximum > 0 {
                    percent = Some(current as f32 * 100.0 / maximum as f32);
                }
            }
            let charging_value = unsafe { CFDictionaryGetValue(description, charging_key.cast()) };
            charging = charging
                || (!charging_value.is_null()
                    && unsafe { CFBooleanGetValue(charging_value.cast()) });
            break;
        }
        unsafe {
            CFRelease(sources.cast());
        }
    }
    unsafe {
        CFRelease(info);
        CFRelease(current_key.cast());
        CFRelease(maximum_key.cast());
        CFRelease(charging_key.cast());
    }
    if let Some(app) = BATTERY_APP.get() {
        crate::ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Battery,
                on: percent.is_some(),
                value: percent,
                label: None,
            },
        );
        crate::ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Charging,
                on: charging,
                value: None,
                label: None,
            },
        );
    }
}
fn number(description: *const CfDictionary, key: *const CfString) -> Option<i32> {
    let value = unsafe { CFDictionaryGetValue(description, key.cast()) };
    if value.is_null() {
        return None;
    }
    let mut output = 0;
    if unsafe { CFNumberGetValue(value.cast(), 3, &mut output) } {
        Some(output)
    } else {
        None
    }
}
fn key(name: &'static CStr) -> *const CfString {
    unsafe { CFStringCreateWithCString(std::ptr::null(), name.as_ptr(), 0x0800_0100) }
}
