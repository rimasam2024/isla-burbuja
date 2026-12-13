//! Núcleo compartido de Isla Burbuja (sin UI).

uniffi::setup_scaffolding!();

pub mod comidas;
pub mod comidas_ffi;
pub mod comidas_net;
pub mod config;
pub mod engine;
pub mod look;
pub mod protocol;
pub mod schema;
pub mod theme;

pub use config::*;
pub use engine::*;
pub use look::*;
pub use protocol::*;
pub use schema::*;
pub use theme::*;

/// Versión del protocolo que entiende este núcleo.
#[uniffi::export]
pub fn protocol_version() -> u32 {
    PROTOCOL_VERSION
}

/// Saludo de prueba para comprobar el puente FFI desde Kotlin/Swift.
#[uniffi::export]
pub fn core_hello(name: String) -> String {
    format!(
        "Hola, {name}, desde isla-core v{}",
        env!("CARGO_PKG_VERSION")
    )
}
