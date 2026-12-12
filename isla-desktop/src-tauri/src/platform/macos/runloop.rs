//! Funciones compartidas para registrar fuentes en el run loop nativo.
use std::ffi::c_void;

#[repr(C)]
struct CfRunLoop(c_void);
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRunLoopGetCurrent() -> *mut CfRunLoop;
    fn CFRunLoopAddSource(loop_ref: *mut CfRunLoop, source: *const c_void, mode: *const c_void);
    fn CFRunLoopRun();
    static kCFRunLoopDefaultMode: *const c_void;
}

pub(super) fn add_source(source: *const c_void) {
    unsafe { CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode) };
}

pub(super) fn run() {
    unsafe { CFRunLoopRun() };
}
