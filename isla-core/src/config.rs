//! Configuración JSON versionada, con migraciones de esquema.
//!
//! Regla: los campos que falten toman su valor por defecto (`serde(default)`),
//! así que añadir un campo no exige migración. Solo los cambios incompatibles
//! (renombrar, cambiar de tipo) suben `CONFIG_SCHEMA` y añaden un paso en
//! `MIGRATIONS`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::protocol::CoreError;

/// Versión actual del esquema de configuración.
pub const CONFIG_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// De dónde sale el color semilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum ColorSource {
    /// Material You en Android; color de acento en Windows y macOS.
    #[default]
    System,
    /// `custom_seed_argb`.
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum SchemeVariant {
    #[default]
    TonalSpot,
    Vibrant,
    Expressive,
    Neutral,
    Monochrome,
    Fidelity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum MotionStyle {
    #[default]
    Expressive,
    Standard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct ThemeConfig {
    pub mode: ThemeMode,
    pub color_source: ColorSource,
    /// Semilla ARGB usada si `color_source` es `Custom` (o si el SO no da color).
    pub custom_seed_argb: u32,
    pub variant: SchemeVariant,
    /// Contraste entre -1.0 y 1.0.
    pub contrast: f64,
    pub motion: MotionStyle,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            color_source: ColorSource::System,
            custom_seed_argb: 0xFF67_50A4,
            variant: SchemeVariant::TonalSpot,
            contrast: 0.0,
            motion: MotionStyle::Expressive,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct BehaviorConfig {
    /// Duración de una notificación en la isla.
    pub notification_ms: u64,
    /// Duración de un aviso de sistema (batería, Bluetooth...).
    pub system_ms: u64,
    /// Tiempo que sigue visible una descarga terminada.
    pub progress_done_ms: u64,
    /// Tiempo en compacto antes de pasar a mini (0 = nunca).
    pub settle_ms: u64,
    /// Expandir al pasar el ratón (escritorio).
    pub hover_expand: bool,
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        Self {
            notification_ms: 4_000,
            system_ms: 3_000,
            progress_done_ms: 2_000,
            settle_ms: 8_000,
            hover_expand: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum AndroidStyle {
    /// Cápsula alrededor de la cámara.
    #[default]
    Capsule,
    /// Cápsula reducida al tamaño de la cámara.
    MiniCapsule,
    /// Círculos a los lados de la cámara.
    Circles,
    /// Arcos alrededor de una cámara perforada.
    Arcs,
}

/// Posición y tamaño en dp, relativos al centro superior del recorte de cámara.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct Placement {
    pub offset_x_dp: f32,
    pub offset_y_dp: f32,
    pub width_dp: f32,
    pub height_dp: f32,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            offset_x_dp: 0.0,
            offset_y_dp: 0.0,
            width_dp: 110.0,
            height_dp: 32.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct AndroidConfig {
    pub style: AndroidStyle,
    /// Calibración en vertical (se guarda aparte para sobrevivir a la rotación).
    pub portrait: Placement,
    pub landscape: Placement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorChoice {
    #[default]
    Primary,
    /// El monitor cuyo nombre coincide con `monitor_name`; si no está, el principal.
    Named,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DesktopConfig {
    pub monitor: MonitorChoice,
    pub monitor_name: String,
    /// Desplazamiento en píxeles lógicos desde el centro del borde superior.
    pub offset_x: f64,
    pub offset_y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct IslandConfig {
    pub schema: u32,
    pub theme: ThemeConfig,
    pub behavior: BehaviorConfig,
    pub android: AndroidConfig,
    pub desktop: DesktopConfig,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            schema: CONFIG_SCHEMA,
            theme: ThemeConfig::default(),
            behavior: BehaviorConfig::default(),
            android: AndroidConfig::default(),
            desktop: DesktopConfig::default(),
        }
    }
}

impl IslandConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        let bad = |msg: String| Err(CoreError::OutOfRange { msg });
        if !(-1.0..=1.0).contains(&self.theme.contrast) {
            return bad(format!("theme.contrast = {}", self.theme.contrast));
        }
        for (name, p) in [
            ("portrait", &self.android.portrait),
            ("landscape", &self.android.landscape),
        ] {
            let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
            if !ok(p.width_dp, 8.0, 600.0) || !ok(p.height_dp, 8.0, 200.0) {
                return bad(format!(
                    "android.{name}: tamaño {}x{}",
                    p.width_dp, p.height_dp
                ));
            }
            if !ok(p.offset_x_dp, -400.0, 400.0) || !ok(p.offset_y_dp, -100.0, 400.0) {
                return bad(format!(
                    "android.{name}: desplazamiento {},{}",
                    p.offset_x_dp, p.offset_y_dp
                ));
            }
        }
        if !self.desktop.offset_x.is_finite() || !self.desktop.offset_y.is_finite() {
            return bad("desktop: desplazamiento no finito".into());
        }
        Ok(())
    }
}

/// Paso de migración: transforma el JSON de la versión `n` a la `n + 1`.
type Migration = fn(&mut Value);

/// `MIGRATIONS[n]` lleva de la versión `n` a la `n + 1`.
const MIGRATIONS: &[Migration] = &[
    // v0 → v1: archivos sin campo `schema` (anteriores al versionado).
    // Su forma es compatible; solo se marcan como v1.
    |_| {},
];

/// Lleva un JSON de configuración de cualquier versión conocida a la actual.
pub fn migrate(mut value: Value) -> Result<Value, CoreError> {
    let obj = value.as_object().ok_or_else(|| CoreError::InvalidJson {
        msg: "la configuración debe ser un objeto JSON".into(),
    })?;
    let mut version = match obj.get("schema") {
        None => 0,
        Some(v) => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| CoreError::InvalidJson {
                msg: "`schema` debe ser un entero positivo".into(),
            })?,
    };
    if version > CONFIG_SCHEMA {
        return Err(CoreError::UnsupportedVersion {
            found: version,
            expected: CONFIG_SCHEMA,
        });
    }
    while version < CONFIG_SCHEMA {
        MIGRATIONS[version as usize](&mut value);
        version += 1;
        value["schema"] = Value::from(version);
    }
    Ok(value)
}

#[uniffi::export]
pub fn config_default() -> IslandConfig {
    IslandConfig::default()
}

/// Lee una configuración JSON, la migra a la versión actual y la valida.
#[uniffi::export]
pub fn config_from_json(json: String) -> Result<IslandConfig, CoreError> {
    let value: Value =
        serde_json::from_str(&json).map_err(|e| CoreError::InvalidJson { msg: e.to_string() })?;
    let config: IslandConfig = serde_json::from_value(migrate(value)?)
        .map_err(|e| CoreError::InvalidJson { msg: e.to_string() })?;
    config.validate()?;
    Ok(config)
}

/// Serializa la configuración (validándola antes), con formato legible.
#[uniffi::export]
pub fn config_to_json(config: IslandConfig) -> Result<String, CoreError> {
    config.validate()?;
    serde_json::to_string_pretty(&config).map_err(|e| CoreError::InvalidJson { msg: e.to_string() })
}
