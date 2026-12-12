//! Fuentes nativas de macOS, registradas en un bucle de eventos dedicado.

mod battery;
pub mod controls;
mod media;
mod microphone;
mod runloop;
mod usb;

use std::thread;
use tauri::AppHandle;

pub fn start(app: AppHandle) {
    thread::Builder::new()
        .name("isla-macos-events".into())
        .spawn(move || {
            battery::start(&app);
            usb::start(&app);
            microphone::start(&app);
            media::start(&app);
            runloop::run();
        })
        .expect("No se pudo iniciar el bucle de eventos de macOS");
}
