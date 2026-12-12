//! Estado del micrófono predeterminado informado por CoreAudio.
use isla_core::{IslandEvent, SystemKind};
use std::ffi::c_void;
use std::sync::OnceLock;
use tauri::AppHandle;

type AudioObjectId = u32;
#[repr(C)]
#[derive(Clone, Copy)]
struct Address {
    selector: u32,
    scope: u32,
    element: u32,
}
static APP: OnceLock<AppHandle> = OnceLock::new();
static mut INPUT_DEVICE: AudioObjectId = 0;
const DEFAULT_INPUT: Address = Address {
    selector: u32::from_be_bytes(*b"dIn "),
    scope: u32::from_be_bytes(*b"glob"),
    element: 0,
};
const RUNNING_SOMEWHERE: Address = Address {
    selector: u32::from_be_bytes(*b"gone"),
    scope: u32::from_be_bytes(*b"glob"),
    element: 0,
};
#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyData(
        object: AudioObjectId,
        address: *const Address,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectAddPropertyListener(
        object: AudioObjectId,
        address: *const Address,
        callback: extern "C" fn(AudioObjectId, u32, *const Address, *mut c_void) -> i32,
        context: *mut c_void,
    ) -> i32;
}
pub(super) fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let mut device = 0;
    let mut size = std::mem::size_of::<AudioObjectId>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            1,
            &DEFAULT_INPUT,
            0,
            std::ptr::null(),
            &mut size,
            (&mut device as *mut AudioObjectId).cast(),
        )
    };
    if status != 0 || device == 0 {
        return;
    }
    unsafe {
        INPUT_DEVICE = device;
    }
    let _ = unsafe {
        AudioObjectAddPropertyListener(device, &RUNNING_SOMEWHERE, changed, std::ptr::null_mut())
    };
    changed(device, 1, &RUNNING_SOMEWHERE, std::ptr::null_mut());
}
extern "C" fn changed(_: AudioObjectId, _: u32, _: *const Address, _: *mut c_void) -> i32 {
    let device = unsafe { INPUT_DEVICE };
    if device == 0 {
        return 0;
    }
    let mut active: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let result = unsafe {
        AudioObjectGetPropertyData(
            device,
            &RUNNING_SOMEWHERE,
            0,
            std::ptr::null(),
            &mut size,
            (&mut active as *mut u32).cast(),
        )
    };
    if result == 0 {
        if let Some(app) = APP.get() {
            crate::ingest(
                app,
                IslandEvent::System {
                    kind: SystemKind::Microphone,
                    on: active != 0,
                    value: None,
                    label: None,
                },
            );
        }
    }
    0
}
