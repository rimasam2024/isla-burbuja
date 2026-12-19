//! Fuentes nativas de Linux por D-Bus (zbus), basadas en señales y sin sondeo.

mod battery;
mod bluetooth;
pub mod controls;
pub mod media;
mod notifications;
mod usb;
pub mod window;

use std::thread;
use tauri::AppHandle;

pub fn start(app: AppHandle) {
    // Detecta en segundo plano los monitores con DDC/CI para que el brillo esté listo.
    controls::prepare();
    // El socket de uevents bloquea el hilo en `recv`, así que va aparte del bucle de D-Bus.
    let usb_app = app.clone();
    thread::Builder::new()
        .name("isla-linux-usb".into())
        .spawn(move || usb::run(&usb_app))
        .expect("No se pudo iniciar el hilo USB de Linux");
    thread::Builder::new()
        .name("isla-linux-events".into())
        .spawn(move || {
            // Cada fuente es independiente: si una falla (p. ej. sin UPower), las demás siguen.
            zbus::block_on(async {
                futures_util::join!(
                    battery::run(&app),
                    bluetooth::run(&app),
                    media::run(&app),
                    notifications::run(&app)
                );
            });
        })
        .expect("No se pudo iniciar el bucle de eventos de Linux");
}
