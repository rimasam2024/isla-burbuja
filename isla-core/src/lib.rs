//! Núcleo compartido de Isla Burbuja (sin UI).

uniffi::setup_scaffolding!();

pub mod protocol;

pub use protocol::*;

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
