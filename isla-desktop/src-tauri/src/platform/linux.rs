//! Fuentes nativas de Linux por D-Bus (zbus), basadas en señales y sin sondeo.

mod battery;
pub mod media;

use std::thread;
use tauri::AppHandle;

pub fn start(app: AppHandle) {
    thread::Builder::new()
        .name("isla-linux-events".into())
        .spawn(move || {
            // Cada fuente es independiente: si una falla (p. ej. sin UPower), las demás siguen.
            zbus::block_on(async {
                futures_util::join!(battery::run(&app), media::run(&app));
            });
        })
        .expect("No se pudo iniciar el bucle de eventos de Linux");
}
