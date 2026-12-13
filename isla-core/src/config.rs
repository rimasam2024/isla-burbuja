//! Configuración JSON versionada, con migraciones de esquema.
//!
//! Regla: los campos que falten toman su valor por defecto (`serde(default)`),
//! así que añadir un campo no exige migración. Solo los cambios incompatibles
//! (renombrar, cambiar de tipo) suben `CONFIG_SCHEMA` y añaden un paso en
//! `MIGRATIONS`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::protocol::CoreError;
use crate::schema::{
    complete_events, default_events, validate_animation, validate_appearance, validate_events,
    validate_placement, validate_profiles, validate_visibility, AnimationConfig, AppearanceConfig,
    EventConfig, HapticsConfig, PinnedConfig, Profile, VisibilityConfig,
};

/// Versión actual del esquema de configuración.
pub const CONFIG_SCHEMA: u32 = 2;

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

/// Acciones asignables a un gesto de la isla en Android.
pub const GESTURE_ACTIONS: &[&str] = &[
    "none",
    "expand",
    "dismiss",
    "open_controls",
    "open_launcher",
    "open_qr",
    "media_play_pause",
    "media_next",
    "media_previous",
    "scroll_to_top",
];

/// Acción de cada gesto sobre la isla (uno de [`GESTURE_ACTIONS`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct GesturesConfig {
    pub tap: String,
    pub double_tap: String,
    pub long_press: String,
    pub swipe_left: String,
    pub swipe_right: String,
    pub swipe_down: String,
}

impl Default for GesturesConfig {
    fn default() -> Self {
        Self {
            tap: "expand".into(),
            double_tap: "open_controls".into(),
            long_press: "open_launcher".into(),
            swipe_left: "media_next".into(),
            swipe_right: "media_previous".into(),
            swipe_down: "scroll_to_top".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct AndroidConfig {
    pub gestures: GesturesConfig,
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

/// Atajos globales del escritorio, como `ctrl+alt+i` (modificadores y tecla unidos por `+`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct ShortcutsConfig {
    pub controls: String,
    pub launcher: String,
    pub clipboard: String,
    pub settings: String,
    /// Hora y fecha.
    pub clock: String,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            controls: "ctrl+alt+i".into(),
            launcher: "ctrl+alt+l".into(),
            clipboard: "ctrl+alt+v".into(),
            settings: "ctrl+alt+o".into(),
            clock: "ctrl+alt+h".into(),
        }
    }
}

const SHORTCUT_MODIFIERS: &[&str] = &["ctrl", "control", "alt", "shift", "super", "cmd", "meta"];

/// Comprueba la forma de un atajo: al menos un modificador y exactamente una tecla.
fn shortcut_is_valid(shortcut: &str) -> bool {
    let parts: Vec<String> = shortcut
        .split('+')
        .map(|part| part.trim().to_ascii_lowercase())
        .collect();
    let (keys, mods): (Vec<_>, Vec<_>) = parts
        .iter()
        .partition(|part| !SHORTCUT_MODIFIERS.contains(&part.as_str()));
    keys.len() == 1 && !keys[0].is_empty() && !mods.is_empty()
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DesktopConfig {
    pub shortcuts: ShortcutsConfig,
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
    /// Perfiles por resolución y orientación (Android) o por monitor (escritorio).
    pub profiles: Vec<Profile>,
    /// Apariencia global; un perfil puede sustituirla.
    pub appearance: AppearanceConfig,
    pub animation: AnimationConfig,
    pub haptics: HapticsConfig,
    pub visibility: VisibilityConfig,
    /// Elementos que se muestran de forma continua.
    pub pinned: PinnedConfig,
    /// Eventos de la mini cápsula (uno por tipo del catálogo).
    pub events: Vec<EventConfig>,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            schema: CONFIG_SCHEMA,
            theme: ThemeConfig::default(),
            behavior: BehaviorConfig::default(),
            android: AndroidConfig::default(),
            desktop: DesktopConfig::default(),
            profiles: Vec::new(),
            appearance: AppearanceConfig::default(),
            animation: AnimationConfig::default(),
            haptics: HapticsConfig::default(),
            visibility: VisibilityConfig::default(),
            pinned: PinnedConfig::default(),
            events: default_events(),
        }
    }
}

impl IslandConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        let bad = |msg: String| Err(CoreError::OutOfRange { msg });
        if !(-1.0..=1.0).contains(&self.theme.contrast) {
            return bad(format!("theme.contrast = {}", self.theme.contrast));
        }
        validate_placement("android.portrait", &self.android.portrait)?;
        validate_placement("android.landscape", &self.android.landscape)?;
        let g = &self.android.gestures;
        for (name, action) in [
            ("tap", &g.tap),
            ("double_tap", &g.double_tap),
            ("long_press", &g.long_press),
            ("swipe_left", &g.swipe_left),
            ("swipe_right", &g.swipe_right),
            ("swipe_down", &g.swipe_down),
        ] {
            if !GESTURE_ACTIONS.contains(&action.as_str()) {
                return bad(format!(
                    "android.gestures.{name}: «{action}» no es una acción"
                ));
            }
        }
        let sc = &self.desktop.shortcuts;
        let all = [
            &sc.controls,
            &sc.launcher,
            &sc.clipboard,
            &sc.settings,
            &sc.clock,
        ];
        for (i, shortcut) in all.iter().enumerate() {
            if !shortcut_is_valid(shortcut) {
                return bad(format!(
                    "desktop.shortcuts: «{shortcut}» no es un atajo válido"
                ));
            }
            let norm = |s: &str| {
                let mut parts: Vec<String> = s
                    .split('+')
                    .map(|p| p.trim().to_ascii_lowercase())
                    .collect();
                parts.sort();
                parts
            };
            if all[..i].iter().any(|other| norm(other) == norm(shortcut)) {
                return bad(format!("desktop.shortcuts: «{shortcut}» está repetido"));
            }
        }
        if !self.desktop.offset_x.is_finite() || !self.desktop.offset_y.is_finite() {
            return bad("desktop: desplazamiento no finito".into());
        }
        validate_profiles(&self.profiles)?;
        validate_appearance("appearance", &self.appearance)?;
        validate_animation(&self.animation)?;
        validate_visibility(&self.visibility)?;
        validate_events(&self.events)?;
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
    // v1 → v2 (Fase 2b): la calibración de Android pasa a ser dos perfiles sin
    // resolución concreta (0×0). Los campos antiguos se conservan hasta que las
    // interfaces lean los perfiles. Las secciones nuevas toman sus valores por defecto.
    seed_profiles_from_android,
];

fn seed_profiles_from_android(value: &mut Value) {
    let Some(obj) = value.as_object_mut() else {
        return;
    };
    if obj.contains_key("profiles") {
        return;
    }
    let mut profiles = Vec::new();
    for orientation in ["portrait", "landscape"] {
        let Some(placement) = obj
            .get("android")
            .and_then(|a| a.get(orientation))
            .filter(|v| v.is_object())
        else {
            continue;
        };
        profiles.push(serde_json::json!({
            "key": { "platform": "android", "orientation": orientation },
            "placement": placement,
        }));
    }
    if !profiles.is_empty() {
        obj.insert("profiles".into(), Value::Array(profiles));
    }
}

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
    let mut config: IslandConfig = serde_json::from_value(migrate(value)?)
        .map_err(|e| CoreError::InvalidJson { msg: e.to_string() })?;
    complete_events(&mut config.events);
    config.validate()?;
    Ok(config)
}

/// Serializa la configuración (validándola antes), con formato legible.
#[uniffi::export]
pub fn config_to_json(config: IslandConfig) -> Result<String, CoreError> {
    config.validate()?;
    serde_json::to_string_pretty(&config).map_err(|e| CoreError::InvalidJson { msg: e.to_string() })
}

#[cfg(test)]
mod portability_tests {
    use super::*;

    #[test]
    fn android_export_imports_on_desktop_and_keeps_both_sections() {
        let mut android = IslandConfig::default();
        android.theme.contrast = 0.5;
        android.android.style = AndroidStyle::Circles;
        let json = config_to_json(android.clone()).unwrap();
        let imported = config_from_json(json).unwrap();
        assert_eq!(imported.theme.contrast, 0.5);
        assert_eq!(imported.android.style, AndroidStyle::Circles);
        assert_eq!(imported.desktop, DesktopConfig::default());
    }

    #[test]
    fn old_files_without_shortcuts_get_defaults() {
        let imported =
            config_from_json(r#"{"schema":1,"desktop":{"offset_x":3.0}}"#.into()).unwrap();
        assert_eq!(imported.desktop.shortcuts, ShortcutsConfig::default());
        assert_eq!(imported.desktop.offset_x, 3.0);
    }

    #[test]
    fn unknown_gesture_action_is_rejected() {
        let mut c = IslandConfig::default();
        c.android.gestures.tap = "volar".into();
        assert!(c.validate().is_err());
        c.android.gestures.tap = "none".into();
        assert!(c.validate().is_ok());
    }

    #[test]
    fn invalid_or_repeated_shortcuts_are_rejected() {
        for bad in ["i", "ctrl+alt", "ctrl+a+b", ""] {
            let mut c = IslandConfig::default();
            c.desktop.shortcuts.controls = bad.into();
            assert!(c.validate().is_err(), "{bad}");
        }
        let mut c = IslandConfig::default();
        c.desktop.shortcuts.launcher = "Alt+Ctrl+I".into();
        assert!(c.validate().is_err());
    }
}
