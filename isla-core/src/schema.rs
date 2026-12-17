//! Esquema de personalización (Fase 2b): perfiles, apariencia, animaciones,
//! hápticos, visibilidad y eventos de la mini cápsula.
//!
//! Es el único contrato entre `isla-core`, Compose y Svelte: las interfaces
//! leen y escriben estos tipos, no definen modelos propios. Las claves propias
//! de una plataforma (hápticos, `hidden_apps` de Android o de escritorio) viajan
//! en el mismo JSON y la otra plataforma las conserva sin usarlas.

use serde::{Deserialize, Serialize};

use crate::config::{ColorSource, Placement};
use crate::protocol::{CoreError, IslandEvent, SystemKind};

/// Máximo de perfiles guardados (evita archivos importados desmesurados).
pub const MAX_PROFILES: usize = 64;
/// Máximo de aplicaciones ocultas.
pub const MAX_HIDDEN_APPS: usize = 2_000;
/// Número máximo de variantes de contenido por evento (índice `0..=MAX_VARIANT`).
pub const MAX_VARIANT: u32 = 15;

// ───────────────────────── Perfiles ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProfilePlatform {
    #[default]
    Android,
    Desktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

impl Orientation {
    pub fn from_size(width_px: u32, height_px: u32) -> Self {
        if width_px > height_px {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        }
    }
}

/// Qué pantalla describe un perfil. `width_px` y `height_px` a 0 significan
/// «cualquier resolución» (perfiles migrados de versiones anteriores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct ProfileKey {
    pub platform: ProfilePlatform,
    /// Identificador del monitor (escritorio); vacío en Android.
    pub display_id: String,
    pub width_px: u32,
    pub height_px: u32,
    pub orientation: Orientation,
    /// Escala del sistema en porcentaje (100 = 1×).
    pub scale_percent: u32,
}

impl Default for ProfileKey {
    fn default() -> Self {
        Self {
            platform: ProfilePlatform::Android,
            display_id: String::new(),
            width_px: 0,
            height_px: 0,
            orientation: Orientation::Portrait,
            scale_percent: 100,
        }
    }
}

/// Tamaño, posición y aspecto de la cápsula para una pantalla concreta.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct Profile {
    pub key: ProfileKey,
    pub placement: Placement,
    /// `None` = usa la apariencia global (`IslandConfig::appearance`).
    pub appearance: Option<AppearanceConfig>,
}

// ───────────────────────── Apariencia ─────────────────────────

/// Color independiente para el modo día y el modo noche (ARGB: el canal alfa
/// es la transparencia).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct DayNightColor {
    /// `System` = Material You (Android) o acento del sistema (escritorio);
    /// los valores ARGB solo se usan con `Custom`.
    pub source: ColorSource,
    pub day_argb: u32,
    pub night_argb: u32,
}

impl DayNightColor {
    pub const fn custom(day_argb: u32, night_argb: u32) -> Self {
        Self {
            source: ColorSource::Custom,
            day_argb,
            night_argb,
        }
    }
}

impl Default for DayNightColor {
    /// Sigue al tema del sistema; los ARGB (negro) solo valen si se pasa a `Custom`.
    fn default() -> Self {
        Self {
            source: ColorSource::System,
            day_argb: 0xFF00_0000,
            night_argb: 0xFF00_0000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct BorderConfig {
    pub enabled: bool,
    pub width_dp: f32,
    pub color: DayNightColor,
}

impl Default for BorderConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            width_dp: 1.0,
            color: DayNightColor::custom(0x33FF_FFFF, 0x33FF_FFFF),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct ShadowConfig {
    pub enabled: bool,
    pub elevation_dp: f32,
    pub color_argb: u32,
}

impl Default for ShadowConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            elevation_dp: 6.0,
            color_argb: 0x6600_0000,
        }
    }
}

/// Degradado que suaviza el recorte de la cámara.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct CutoutGradientConfig {
    pub enabled: bool,
    pub strength_percent: u32,
}

impl Default for CutoutGradientConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            strength_percent: 50,
        }
    }
}

/// Luz suave alrededor de la cápsula.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct GlowConfig {
    pub enabled: bool,
    pub radius_dp: f32,
    pub intensity_percent: u32,
    pub color: DayNightColor,
}

impl Default for GlowConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            radius_dp: 12.0,
            intensity_percent: 60,
            color: DayNightColor {
                source: ColorSource::System,
                ..DayNightColor::custom(0xFF67_50A4, 0xFFD0_BCFF)
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum TouchEffect {
    None,
    #[default]
    Ripple,
    Pulse,
    Glow,
}

/// Opacidad del fondo de la isla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMode {
    /// Fondo opaco.
    #[default]
    Solid,
    /// Fondo semitransparente (opacidad en `opacity_percent`).
    Translucent,
    /// Sin fondo: solo contenido, con sombra de texto para leerse.
    Transparent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct SurfaceConfig {
    pub mode: SurfaceMode,
    /// Opacidad del fondo en modo translúcido (20 a 95).
    pub opacity_percent: u32,
}

impl Default for SurfaceConfig {
    fn default() -> Self {
        Self {
            mode: SurfaceMode::Solid,
            opacity_percent: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct AppearanceConfig {
    pub background: DayNightColor,
    pub surface: SurfaceConfig,
    pub border: BorderConfig,
    pub shadow: ShadowConfig,
    pub cutout_gradient: CutoutGradientConfig,
    pub glow: GlowConfig,
    pub touch_effect: TouchEffect,
}

// ───────────────────────── Animaciones ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExpansionStyle {
    /// «Como una fruta»: orgánico.
    #[default]
    Fruit,
    /// «Como un robot»: geométrico.
    Robot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum BounceLevel {
    None,
    #[default]
    Normal,
    High,
    Max,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct AnimationConfig {
    pub expansion: ExpansionStyle,
    pub bounce: BounceLevel,
    /// Duración relativa: 100 = la de los tokens de movimiento.
    pub duration_percent: u32,
    /// «Disminuir animaciones»: sin rebote ni efectos de entrada.
    pub reduce: bool,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        Self {
            expansion: ExpansionStyle::Fruit,
            bounce: BounceLevel::Normal,
            duration_percent: 100,
            reduce: false,
        }
    }
}

// ───────────────────────── Hápticos y visibilidad ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum HapticIntensity {
    None,
    Light,
    #[default]
    Medium,
    Strong,
}

/// Solo Android; el escritorio conserva los valores sin usarlos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct HapticsConfig {
    pub intensity: HapticIntensity,
    /// Expandir, minimizar y contraer.
    pub open_close: bool,
    /// Toques, deslizamientos y cambio de tarjeta.
    pub gestures: bool,
    /// Interruptores, sliders y botones de los ajustes.
    pub in_app: bool,
}

impl Default for HapticsConfig {
    fn default() -> Self {
        Self {
            intensity: HapticIntensity::Medium,
            open_close: true,
            gestures: true,
            in_app: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct VisibilityConfig {
    /// Mostrar tarjetas en la pantalla de bloqueo (por defecto no: pueden llevar contenido privado).
    pub lock_screen: bool,
    /// Ocultar la isla con una aplicación a pantalla completa en primer plano.
    pub hide_fullscreen: bool,
    /// Aplicaciones donde la isla no se muestra: paquete (Android) o nombre del
    /// proceso (escritorio). Por defecto no hay ninguna.
    pub hidden_apps: Vec<String>,
}

impl Default for VisibilityConfig {
    fn default() -> Self {
        Self {
            lock_screen: false,
            hide_fullscreen: true,
            hidden_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct PinnedConfig {
    /// Hora siempre visible (cápsula en reposo y tarjeta desplegada vacía).
    pub clock: bool,
    /// Fecha de hoy en la tarjeta desplegada vacía.
    pub calendar: bool,
    /// Accesos de la barra inferior de la isla desplegada.
    pub torch: bool,
    pub qr: bool,
    pub controls: bool,
    pub launcher: bool,
}

impl Default for PinnedConfig {
    fn default() -> Self {
        Self {
            clock: false,
            calendar: true,
            torch: true,
            qr: true,
            controls: true,
            launcher: true,
        }
    }
}

/// ¿Debe verse la isla? Oculta con el teléfono bloqueado si `lock_screen` está
/// desactivado y mientras la aplicación en primer plano esté en `hidden_apps`.
/// `hide_fullscreen` lo decide cada plataforma, que es quien conoce la pantalla.
#[uniffi::export]
pub fn island_visible(
    visibility: VisibilityConfig,
    foreground_app: Option<String>,
    locked: bool,
) -> bool {
    if locked && !visibility.lock_screen {
        return false;
    }
    match foreground_app {
        Some(app) => !visibility.hidden_apps.contains(&app),
        None => true,
    }
}

// ───────────────────────── Eventos de la mini cápsula ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ChargeStarted,
    ChargeStopped,
    BatteryLow,
    PowerSaverOn,
    PowerSaverOff,
    WifiConnected,
    WifiDisconnected,
    HotspotOn,
    HotspotOff,
    VpnOn,
    VpnOff,
    BluetoothOn,
    BluetoothOff,
    HeadphonesConnected,
    HeadphonesDisconnected,
    LocationOn,
    LocationOff,
    DeviceUnlocked,
    SoundModeChanged,
    DndOn,
    DndOff,
    AdaptiveBrightnessOn,
    AdaptiveBrightnessOff,
    DarkThemeChanged,
    AutoRotateOn,
    AutoRotateOff,
    UsbConnected,
    UsbDisconnected,
    PeripheralBattery,
    MicrophoneInUse,
    CameraInUse,
}

impl EventKind {
    /// Catálogo completo, en el orden en que se muestra en los ajustes.
    pub const ALL: [EventKind; 31] = [
        EventKind::ChargeStarted,
        EventKind::ChargeStopped,
        EventKind::BatteryLow,
        EventKind::PowerSaverOn,
        EventKind::PowerSaverOff,
        EventKind::WifiConnected,
        EventKind::WifiDisconnected,
        EventKind::HotspotOn,
        EventKind::HotspotOff,
        EventKind::VpnOn,
        EventKind::VpnOff,
        EventKind::BluetoothOn,
        EventKind::BluetoothOff,
        EventKind::HeadphonesConnected,
        EventKind::HeadphonesDisconnected,
        EventKind::LocationOn,
        EventKind::LocationOff,
        EventKind::DeviceUnlocked,
        EventKind::SoundModeChanged,
        EventKind::DndOn,
        EventKind::DndOff,
        EventKind::AdaptiveBrightnessOn,
        EventKind::AdaptiveBrightnessOff,
        EventKind::DarkThemeChanged,
        EventKind::AutoRotateOn,
        EventKind::AutoRotateOff,
        EventKind::UsbConnected,
        EventKind::UsbDisconnected,
        EventKind::PeripheralBattery,
        EventKind::MicrophoneInUse,
        EventKind::CameraInUse,
    ];
}

/// Lado de la cámara en el que aparece el evento (indicador L / R).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum EventSide {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum ContentAnimation {
    #[default]
    Fixed,
    Motion,
    Struck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    #[default]
    Filled,
    Tonal,
    Simple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum IconShape {
    #[default]
    Squircle,
    RoundedSquare,
    Square,
    Circle,
    Organic,
    Oval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum IconEffect {
    #[default]
    Normal,
    Glass,
    SoftGlass,
    Hue,
    Hologram,
}

/// Efecto al dispararse el evento (pestaña 4 del editor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum EntryAnimation {
    #[default]
    None,
    Sparks,
    Radar,
    Ripple,
    Halo,
    Pixels,
    Glyph,
    Vice,
    Gemini,
    Halftone,
    Outline,
}

/// Pestaña 1: contenido y movimiento.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct EventContent {
    /// Variante del icono (`0..=MAX_VARIANT`).
    pub variant: u32,
    pub animation: ContentAnimation,
    /// Velocidad de la animación: 100 = 1×.
    pub speed_percent: u32,
}

impl Default for EventContent {
    fn default() -> Self {
        Self {
            variant: 0,
            animation: ContentAnimation::Fixed,
            speed_percent: 100,
        }
    }
}

/// Pestaña 2: estilo, forma y efecto del icono.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct EventIcon {
    pub style: IconStyle,
    pub shape: IconShape,
    pub effect: IconEffect,
}

impl Default for EventIcon {
    fn default() -> Self {
        Self {
            style: IconStyle::Filled,
            shape: IconShape::Squircle,
            effect: IconEffect::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(default)]
pub struct EventConfig {
    pub kind: EventKind,
    pub enabled: bool,
    pub side: EventSide,
    /// Solo `BatteryLow`: porcentaje que dispara el aviso (1 a 100).
    pub threshold_percent: Option<u32>,
    pub content: EventContent,
    pub icon: EventIcon,
    /// Pestaña 3: color de día y de noche (Monet o propio).
    pub color: DayNightColor,
    pub entry: EntryAnimation,
}

impl EventConfig {
    pub fn new(kind: EventKind) -> Self {
        Self {
            kind,
            enabled: true,
            side: EventSide::Left,
            threshold_percent: (kind == EventKind::BatteryLow).then_some(5),
            content: EventContent::default(),
            icon: EventIcon::default(),
            color: DayNightColor {
                source: ColorSource::System,
                ..DayNightColor::custom(0xFF67_50A4, 0xFFD0_BCFF)
            },
            entry: EntryAnimation::None,
        }
    }
}

impl Default for EventConfig {
    fn default() -> Self {
        Self::new(EventKind::ChargeStarted)
    }
}

/// Un evento por cada tipo del catálogo, todos activados.
pub fn default_events() -> Vec<EventConfig> {
    EventKind::ALL
        .iter()
        .map(|k| EventConfig::new(*k))
        .collect()
}

/// Añade, con sus valores por defecto, los eventos del catálogo que falten
/// (p. ej. un archivo importado con `events: []`). No toca los que ya están.
pub fn complete_events(events: &mut Vec<EventConfig>) {
    for kind in EventKind::ALL {
        if !events.iter().any(|e| e.kind == kind) {
            events.push(EventConfig::new(kind));
        }
    }
}

/// Evento del catálogo que corresponde a un cambio del sistema. `None` si el
/// cambio no es un evento configurable (p. ej. el micrófono dejando de usarse).
pub fn event_kind_for(kind: SystemKind, on: bool) -> Option<EventKind> {
    let pick = |a: EventKind, b: EventKind| Some(if on { a } else { b });
    match kind {
        SystemKind::Charging => pick(EventKind::ChargeStarted, EventKind::ChargeStopped),
        SystemKind::Battery => Some(EventKind::BatteryLow),
        SystemKind::Wifi => pick(EventKind::WifiConnected, EventKind::WifiDisconnected),
        SystemKind::Bluetooth => pick(EventKind::BluetoothOn, EventKind::BluetoothOff),
        SystemKind::Location => pick(EventKind::LocationOn, EventKind::LocationOff),
        SystemKind::PowerSaver => pick(EventKind::PowerSaverOn, EventKind::PowerSaverOff),
        SystemKind::Usb => pick(EventKind::UsbConnected, EventKind::UsbDisconnected),
        SystemKind::Unlock => on.then_some(EventKind::DeviceUnlocked),
        SystemKind::Microphone => on.then_some(EventKind::MicrophoneInUse),
        SystemKind::Camera => on.then_some(EventKind::CameraInUse),
        SystemKind::Hotspot => pick(EventKind::HotspotOn, EventKind::HotspotOff),
        SystemKind::Vpn => pick(EventKind::VpnOn, EventKind::VpnOff),
        SystemKind::Headphones => pick(
            EventKind::HeadphonesConnected,
            EventKind::HeadphonesDisconnected,
        ),
        SystemKind::SoundMode => Some(EventKind::SoundModeChanged),
        SystemKind::Dnd => pick(EventKind::DndOn, EventKind::DndOff),
        SystemKind::AdaptiveBrightness => pick(
            EventKind::AdaptiveBrightnessOn,
            EventKind::AdaptiveBrightnessOff,
        ),
        SystemKind::DarkTheme => Some(EventKind::DarkThemeChanged),
        SystemKind::AutoRotate => pick(EventKind::AutoRotateOn, EventKind::AutoRotateOff),
    }
}

/// Cambio del sistema de ejemplo que dispara `kind`; sirve para la vista previa
/// del editor. `None` para los eventos que aún no tienen origen.
pub fn event_sample(kind: EventKind, threshold_percent: Option<u32>) -> Option<IslandEvent> {
    use SystemKind as S;
    let (system, on, value, label): (S, bool, Option<f32>, Option<&str>) = match kind {
        EventKind::ChargeStarted => (S::Charging, true, None, None),
        EventKind::ChargeStopped => (S::Charging, false, None, None),
        EventKind::BatteryLow => (
            S::Battery,
            true,
            Some(threshold_percent.unwrap_or(5) as f32),
            None,
        ),
        EventKind::PowerSaverOn => (S::PowerSaver, true, None, None),
        EventKind::PowerSaverOff => (S::PowerSaver, false, None, None),
        EventKind::WifiConnected => (S::Wifi, true, None, None),
        EventKind::WifiDisconnected => (S::Wifi, false, None, None),
        EventKind::HotspotOn => (S::Hotspot, true, None, None),
        EventKind::HotspotOff => (S::Hotspot, false, None, None),
        EventKind::VpnOn => (S::Vpn, true, None, None),
        EventKind::VpnOff => (S::Vpn, false, None, None),
        EventKind::BluetoothOn => (S::Bluetooth, true, None, None),
        EventKind::BluetoothOff => (S::Bluetooth, false, None, None),
        EventKind::HeadphonesConnected => (S::Headphones, true, None, None),
        EventKind::HeadphonesDisconnected => (S::Headphones, false, None, None),
        EventKind::LocationOn => (S::Location, true, None, None),
        EventKind::LocationOff => (S::Location, false, None, None),
        EventKind::DeviceUnlocked => (S::Unlock, true, None, None),
        EventKind::SoundModeChanged => (S::SoundMode, true, None, Some("Vibración")),
        EventKind::DndOn => (S::Dnd, true, None, None),
        EventKind::DndOff => (S::Dnd, false, None, None),
        EventKind::AdaptiveBrightnessOn => (S::AdaptiveBrightness, true, None, None),
        EventKind::AdaptiveBrightnessOff => (S::AdaptiveBrightness, false, None, None),
        EventKind::DarkThemeChanged => (S::DarkTheme, true, None, Some("Oscuro")),
        EventKind::AutoRotateOn => (S::AutoRotate, true, None, None),
        EventKind::AutoRotateOff => (S::AutoRotate, false, None, None),
        EventKind::UsbConnected => (S::Usb, true, None, None),
        EventKind::UsbDisconnected => (S::Usb, false, None, None),
        EventKind::MicrophoneInUse => (S::Microphone, true, None, None),
        EventKind::CameraInUse => (S::Camera, true, None, None),
        EventKind::PeripheralBattery => return None,
    };
    Some(IslandEvent::System {
        kind: system,
        on,
        value,
        label: label.map(str::to_owned),
    })
}

#[uniffi::export(name = "event_sample")]
fn event_sample_ffi(kind: EventKind, threshold_percent: Option<u32>) -> Option<IslandEvent> {
    event_sample(kind, threshold_percent)
}

/// Configuración del evento que dispara un cambio del sistema, si existe.
pub fn system_event_config(
    events: &[EventConfig],
    kind: SystemKind,
    on: bool,
) -> Option<&EventConfig> {
    let k = event_kind_for(kind, on)?;
    events.iter().find(|e| e.kind == k)
}

/// ¿Debe mostrarse este cambio del sistema? `false` si el evento está
/// desactivado o, para la batería, si el nivel supera el umbral de aviso.
/// Lo que no es un evento configurable, o no tiene configuración, se muestra.
pub fn system_event_allowed(
    events: &[EventConfig],
    kind: SystemKind,
    on: bool,
    value: Option<f32>,
) -> bool {
    let Some(cfg) = system_event_config(events, kind, on) else {
        return true;
    };
    if !cfg.enabled {
        return false;
    }
    if cfg.kind == EventKind::BatteryLow {
        if let (Some(level), Some(threshold)) = (value, cfg.threshold_percent) {
            return level <= threshold as f32;
        }
    }
    true
}

#[uniffi::export(name = "event_catalog_default")]
pub fn event_catalog_default() -> Vec<EventConfig> {
    default_events()
}

// ───────────────────────── Perfiles: búsqueda y alta ─────────────────────────

fn size_distance(a: &ProfileKey, b: &ProfileKey) -> u64 {
    if a.width_px == 0 || a.height_px == 0 || b.width_px == 0 || b.height_px == 0 {
        return u64::from(u32::MAX);
    }
    u64::from(a.width_px.abs_diff(b.width_px)) + u64::from(a.height_px.abs_diff(b.height_px))
}

/// Perfil que corresponde a `key`: el exacto, o uno nuevo creado a partir del
/// más parecido (misma plataforma; primero mismo monitor y orientación, luego
/// resolución cercana), o uno por defecto. No modifica la configuración:
/// quien lo use decide si lo guarda con [`profile_upsert`].
#[uniffi::export]
pub fn profile_resolve(profiles: Vec<Profile>, key: ProfileKey) -> Profile {
    if let Some(exact) = profiles.iter().find(|p| p.key == key) {
        return exact.clone();
    }
    let best = profiles
        .iter()
        .filter(|p| p.key.platform == key.platform)
        .min_by_key(|p| {
            (
                p.key.display_id != key.display_id,
                p.key.orientation != key.orientation,
                size_distance(&p.key, &key),
            )
        });
    match best {
        Some(p) => Profile {
            key,
            placement: p.placement,
            appearance: p.appearance.clone(),
        },
        None => Profile {
            key,
            ..Profile::default()
        },
    }
}

/// Sustituye el perfil con la misma clave o lo añade (máximo [`MAX_PROFILES`]).
#[uniffi::export]
pub fn profile_upsert(profiles: Vec<Profile>, profile: Profile) -> Result<Vec<Profile>, CoreError> {
    let mut profiles = profiles;
    match profiles.iter_mut().find(|p| p.key == profile.key) {
        Some(slot) => *slot = profile,
        None => {
            if profiles.len() >= MAX_PROFILES {
                return Err(CoreError::OutOfRange {
                    msg: format!("profiles: máximo {MAX_PROFILES} perfiles"),
                });
            }
            profiles.push(profile);
        }
    }
    validate_profiles(&profiles)?;
    Ok(profiles)
}

// ───────────────────────── Validación ─────────────────────────

fn bad<T>(msg: String) -> Result<T, CoreError> {
    Err(CoreError::OutOfRange { msg })
}

fn in_f32(v: f32, lo: f32, hi: f32) -> bool {
    v.is_finite() && (lo..=hi).contains(&v)
}

fn check_range(what: &str, v: u32, lo: u32, hi: u32) -> Result<(), CoreError> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        bad(format!("{what} = {v} (rango {lo}..={hi})"))
    }
}

pub(crate) fn validate_placement(name: &str, p: &Placement) -> Result<(), CoreError> {
    if !in_f32(p.width_dp, 8.0, 600.0) || !in_f32(p.height_dp, 8.0, 200.0) {
        return bad(format!("{name}: tamaño {}x{}", p.width_dp, p.height_dp));
    }
    if !in_f32(p.offset_x_dp, -400.0, 400.0) || !in_f32(p.offset_y_dp, -100.0, 400.0) {
        return bad(format!(
            "{name}: desplazamiento {},{}",
            p.offset_x_dp, p.offset_y_dp
        ));
    }
    Ok(())
}

pub(crate) fn validate_appearance(name: &str, a: &AppearanceConfig) -> Result<(), CoreError> {
    check_range(
        &format!("{name}.surface.opacity_percent"),
        a.surface.opacity_percent,
        20,
        95,
    )?;
    if !in_f32(a.border.width_dp, 0.0, 16.0) {
        return bad(format!("{name}.border.width_dp = {}", a.border.width_dp));
    }
    if !in_f32(a.shadow.elevation_dp, 0.0, 48.0) {
        return bad(format!(
            "{name}.shadow.elevation_dp = {}",
            a.shadow.elevation_dp
        ));
    }
    check_range(
        &format!("{name}.cutout_gradient.strength_percent"),
        a.cutout_gradient.strength_percent,
        0,
        100,
    )?;
    if !in_f32(a.glow.radius_dp, 0.0, 64.0) {
        return bad(format!("{name}.glow.radius_dp = {}", a.glow.radius_dp));
    }
    check_range(
        &format!("{name}.glow.intensity_percent"),
        a.glow.intensity_percent,
        0,
        100,
    )
}

pub(crate) fn validate_profiles(profiles: &[Profile]) -> Result<(), CoreError> {
    if profiles.len() > MAX_PROFILES {
        return bad(format!(
            "profiles: {} perfiles (máximo {MAX_PROFILES})",
            profiles.len()
        ));
    }
    for (i, p) in profiles.iter().enumerate() {
        if profiles[..i].iter().any(|other| other.key == p.key) {
            return bad(format!("profiles[{i}]: clave repetida"));
        }
        if p.key.display_id.len() > 256 {
            return bad(format!("profiles[{i}].key.display_id demasiado largo"));
        }
        check_range(
            &format!("profiles[{i}].key.scale_percent"),
            p.key.scale_percent,
            50,
            500,
        )?;
        for (what, v) in [("width_px", p.key.width_px), ("height_px", p.key.height_px)] {
            if v > 20_000 {
                return bad(format!("profiles[{i}].key.{what} = {v}"));
            }
        }
        validate_placement(&format!("profiles[{i}].placement"), &p.placement)?;
        if let Some(a) = &p.appearance {
            validate_appearance(&format!("profiles[{i}].appearance"), a)?;
        }
    }
    Ok(())
}

pub(crate) fn validate_animation(a: &AnimationConfig) -> Result<(), CoreError> {
    check_range("animation.duration_percent", a.duration_percent, 25, 300)
}

pub(crate) fn validate_visibility(v: &VisibilityConfig) -> Result<(), CoreError> {
    if v.hidden_apps.len() > MAX_HIDDEN_APPS {
        return bad(format!("visibility.hidden_apps: máximo {MAX_HIDDEN_APPS}"));
    }
    for (i, app) in v.hidden_apps.iter().enumerate() {
        if app.trim().is_empty() || app.len() > 256 {
            return bad(format!(
                "visibility.hidden_apps[{i}] no es un nombre válido"
            ));
        }
        if v.hidden_apps[..i].contains(app) {
            return bad(format!("visibility.hidden_apps: «{app}» está repetida"));
        }
    }
    Ok(())
}

pub(crate) fn validate_events(events: &[EventConfig]) -> Result<(), CoreError> {
    for (i, e) in events.iter().enumerate() {
        let name = format!("events[{:?}]", e.kind);
        if events[..i].iter().any(|other| other.kind == e.kind) {
            return bad(format!("{name}: evento repetido"));
        }
        check_range(
            &format!("{name}.content.variant"),
            e.content.variant,
            0,
            MAX_VARIANT,
        )?;
        check_range(
            &format!("{name}.content.speed_percent"),
            e.content.speed_percent,
            25,
            400,
        )?;
        match (e.kind, e.threshold_percent) {
            (EventKind::BatteryLow, Some(t)) => {
                check_range(&format!("{name}.threshold_percent"), t, 1, 100)?
            }
            (EventKind::BatteryLow, None) => {}
            (_, Some(_)) => {
                return bad(format!(
                    "{name}.threshold_percent solo vale para battery_low"
                ));
            }
            (_, None) => {}
        }
    }
    Ok(())
}

// ───────────────────────── Escritorio: desplazamiento por perfil ─────────────────────────

/// Desplazamiento (x, y) de la isla en píxeles lógicos para la pantalla `key`.
/// Mientras no exista ningún perfil de escritorio se usan los campos antiguos
/// `desktop.offset_x` y `desktop.offset_y`.
pub fn desktop_offsets(config: &crate::config::IslandConfig, key: &ProfileKey) -> (f64, f64) {
    if !config
        .profiles
        .iter()
        .any(|p| p.key.platform == ProfilePlatform::Desktop)
    {
        return (config.desktop.offset_x, config.desktop.offset_y);
    }
    let placement = profile_resolve(config.profiles.clone(), key.clone()).placement;
    (
        f64::from(placement.offset_x_dp),
        f64::from(placement.offset_y_dp),
    )
}

/// Guarda el desplazamiento en el perfil de `key` (lo crea si no existe) sin
/// tocar el resto de la configuración si el valor no es válido.
pub fn set_desktop_offsets(
    config: &mut crate::config::IslandConfig,
    key: ProfileKey,
    x: f64,
    y: f64,
) -> Result<(), CoreError> {
    let mut profile = profile_resolve(config.profiles.clone(), key);
    profile.placement.offset_x_dp = x as f32;
    profile.placement.offset_y_dp = y as f32;
    validate_placement("desktop.offset", &profile.placement)?;
    config.profiles = profile_upsert(config.profiles.clone(), profile)?;
    Ok(())
}

/// Apariencia que se aplica en la pantalla `key`: la del perfil si la tiene
/// y, si no, la global.
pub fn effective_appearance(
    config: &crate::config::IslandConfig,
    key: &ProfileKey,
) -> AppearanceConfig {
    profile_resolve(config.profiles.clone(), key.clone())
        .appearance
        .unwrap_or_else(|| config.appearance.clone())
}
