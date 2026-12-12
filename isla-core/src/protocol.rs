//! Protocolo v1 de Isla Burbuja.
//!
//! `IslandEvent` es la señal que emite una fuente (multimedia, notificación,
//! hardware o un proveedor de tarjetas). Viaja dentro de un `Envelope` en JSON,
//! tanto entre la capa nativa y el núcleo como entre dispositivos (Fase 6).

use serde::{Deserialize, Serialize};

/// Versión del protocolo. Se sube cuando hay un cambio incompatible.
pub const PROTOCOL_VERSION: u32 = 1;

/// Prioridad de una tarjeta: decide cuál se muestra si hay varias activas.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    Normal,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct CardAction {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Tarjeta genérica que aporta un proveedor (p. ej. Comidas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Card {
    pub id: String,
    pub provider: String,
    pub priority: Priority,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Progreso entre 0.0 y 1.0, si la tarjeta lo tiene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    #[serde(default)]
    pub actions: Vec<CardAction>,
    /// Momento (ms desde epoch) en que la tarjeta deja de ser válida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum CallState {
    Ringing,
    Active,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    Battery,
    Charging,
    Bluetooth,
    Usb,
    Wifi,
    Location,
    PowerSaver,
    Unlock,
    Microphone,
    Camera,
    Hotspot,
    Vpn,
    Headphones,
    /// Cambio del modo de timbre; `label` lleva el modo.
    SoundMode,
    Dnd,
    AdaptiveBrightness,
    /// Cambio de tema claro/oscuro; `on` = oscuro.
    DarkTheme,
    AutoRotate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IslandEvent {
    Media {
        app: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        artist: Option<String>,
        playing: bool,
        position_ms: u64,
        duration_ms: u64,
    },
    Notification {
        id: String,
        app: String,
        title: String,
        body: String,
        can_reply: bool,
    },
    Progress {
        id: String,
        label: String,
        /// Entre 0.0 y 1.0.
        fraction: f32,
        done: bool,
    },
    Call {
        id: String,
        caller: String,
        state: CallState,
    },
    System {
        kind: SystemKind,
        /// Estado activo o conectado.
        on: bool,
        /// Valor opcional (p. ej. porcentaje de batería 0-100).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    Provider {
        card: Card,
    },
    Dismiss {
        id: String,
    },
}

/// Sobre que acompaña a cada evento.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Envelope {
    pub v: u32,
    pub device: String,
    pub ts_ms: u64,
    pub event: IslandEvent,
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("JSON no válido: {msg}")]
    InvalidJson { msg: String },
    #[error("versión de protocolo no soportada: {found} (se espera {expected})")]
    UnsupportedVersion { found: u32, expected: u32 },
    #[error("valor fuera de rango: {msg}")]
    OutOfRange { msg: String },
}

impl Envelope {
    pub fn new(device: impl Into<String>, ts_ms: u64, event: IslandEvent) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            device: device.into(),
            ts_ms,
            event,
        }
    }

    /// Comprueba versión y rangos.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.v != PROTOCOL_VERSION {
            return Err(CoreError::UnsupportedVersion {
                found: self.v,
                expected: PROTOCOL_VERSION,
            });
        }
        let check = |x: f32, what: &str| {
            if x.is_finite() && (0.0..=1.0).contains(&x) {
                Ok(())
            } else {
                Err(CoreError::OutOfRange {
                    msg: format!("{what} = {x}"),
                })
            }
        };
        match &self.event {
            IslandEvent::Progress { fraction, .. } => check(*fraction, "fraction"),
            IslandEvent::Provider { card } => {
                card.progress.map_or(Ok(()), |p| check(p, "progress"))
            }
            _ => Ok(()),
        }
    }
}

/// Serializa un sobre a JSON (validándolo antes).
#[uniffi::export]
pub fn encode_envelope(envelope: Envelope) -> Result<String, CoreError> {
    envelope.validate()?;
    serde_json::to_string(&envelope).map_err(|e| CoreError::InvalidJson { msg: e.to_string() })
}

/// Lee un sobre JSON y lo valida.
#[uniffi::export]
pub fn decode_envelope(json: String) -> Result<Envelope, CoreError> {
    let env: Envelope =
        serde_json::from_str(&json).map_err(|e| CoreError::InvalidJson { msg: e.to_string() })?;
    env.validate()?;
    Ok(env)
}
