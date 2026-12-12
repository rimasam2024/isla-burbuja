//! Altas y bajas USB notificadas por IOKit.
use isla_core::{IslandEvent, SystemKind};
use std::ffi::{CString, c_char, c_void};
use std::sync::{
    OnceLock,
    atomic::{AtomicI32, Ordering},
};
use tauri::AppHandle;

type IoIterator = u32;
#[repr(C)]
struct NotificationPort(c_void);
static APP: OnceLock<AppHandle> = OnceLock::new();
static DEVICES: AtomicI32 = AtomicI32::new(0);
const FIRST_MATCH: &[u8] = b"IOServiceFirstMatch\0";
const TERMINATED: &[u8] = b"IOServiceTerminate\0";
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IONotificationPortCreate(master_port: u32) -> *mut NotificationPort;
    fn IONotificationPortGetRunLoopSource(port: *mut NotificationPort) -> *mut c_void;
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceAddMatchingNotification(
        port: *mut NotificationPort,
        kind: *const c_char,
        matching: *mut c_void,
        callback: extern "C" fn(*mut c_void, IoIterator),
        context: *mut c_void,
        iterator: *mut IoIterator,
    ) -> i32;
    fn IOIteratorNext(iterator: IoIterator) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
}
pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // SystemKind::Usb representa si hay al menos un dispositivo USB conectado.
    let port = unsafe { IONotificationPortCreate(0) };
    if port.is_null() {
        return;
    }
    let source = unsafe { IONotificationPortGetRunLoopSource(port) };
    if source.is_null() {
        return;
    }
    super::runloop::add_source(source);
    for (name, state) in [(FIRST_MATCH, true), (TERMINATED, false)] {
        let service = CString::new("IOUSBHostDevice").unwrap();
        let matching = unsafe { IOServiceMatching(service.as_ptr()) };
        if matching.is_null() {
            continue;
        }
        let mut iterator = 0;
        let callback = if state {
            attached as extern "C" fn(*mut c_void, IoIterator)
        } else {
            detached as extern "C" fn(*mut c_void, IoIterator)
        };
        let status = unsafe {
            IOServiceAddMatchingNotification(
                port,
                name.as_ptr().cast(),
                matching,
                callback,
                std::ptr::null_mut(),
                &mut iterator,
            )
        };
        if status == 0 {
            let count = drain(iterator) as i32;
            if state {
                let total = DEVICES.fetch_add(count, Ordering::Relaxed) + count;
                emit(total > 0);
            }
        }
    }
}
extern "C" fn attached(_: *mut c_void, iterator: IoIterator) {
    let count = drain(iterator) as i32;
    if count > 0 {
        emit(DEVICES.fetch_add(count, Ordering::Relaxed) + count > 0);
    }
}
extern "C" fn detached(_: *mut c_void, iterator: IoIterator) {
    let count = drain(iterator) as i32;
    if count > 0 {
        let mut previous = DEVICES.load(Ordering::Relaxed);
        loop {
            let next = (previous - count).max(0);
            match DEVICES.compare_exchange_weak(
                previous,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(current) => previous = current,
            }
        }
        emit(previous > count);
    }
}
fn drain(iterator: IoIterator) -> usize {
    let mut count = 0;
    loop {
        let service = unsafe { IOIteratorNext(iterator) };
        if service == 0 {
            break;
        }
        count += 1;
        unsafe {
            IOObjectRelease(service);
        }
    }
    count
}
fn emit(connected: bool) {
    if let Some(app) = APP.get() {
        crate::ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Usb,
                on: connected,
                value: None,
                label: Some("USB".into()),
            },
        );
    }
}
