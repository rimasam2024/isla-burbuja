//! Tokens de tema: color M3 (a partir de una semilla) y resortes de movimiento.
//!
//! Se definen una sola vez aquí y se llevan a Compose (registros UniFFI) y a
//! CSS (`css_theme`, con los resortes muestreados como `linear()`).

use std::fmt::Write as _;

use material_colors::{color::Rgb, dynamic_color::Variant, scheme::Scheme, theme::ThemeBuilder};
use serde::{Deserialize, Serialize};

use crate::config::{MotionStyle, SchemeVariant};

/// Roles de color M3 en ARGB (`0xAARRGGBB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ColorRoles {
    pub primary: u32,
    pub on_primary: u32,
    pub primary_container: u32,
    pub on_primary_container: u32,
    pub inverse_primary: u32,
    pub secondary: u32,
    pub on_secondary: u32,
    pub secondary_container: u32,
    pub on_secondary_container: u32,
    pub tertiary: u32,
    pub on_tertiary: u32,
    pub tertiary_container: u32,
    pub on_tertiary_container: u32,
    pub error: u32,
    pub on_error: u32,
    pub error_container: u32,
    pub on_error_container: u32,
    pub surface: u32,
    pub surface_dim: u32,
    pub surface_bright: u32,
    pub surface_container_lowest: u32,
    pub surface_container_low: u32,
    pub surface_container: u32,
    pub surface_container_high: u32,
    pub surface_container_highest: u32,
    pub on_surface: u32,
    pub on_surface_variant: u32,
    pub outline: u32,
    pub outline_variant: u32,
    pub inverse_surface: u32,
    pub inverse_on_surface: u32,
    pub scrim: u32,
    pub shadow: u32,
}

impl ColorRoles {
    /// Pares (nombre CSS, valor) en un orden estable.
    pub fn entries(&self) -> [(&'static str, u32); 33] {
        [
            ("primary", self.primary),
            ("on-primary", self.on_primary),
            ("primary-container", self.primary_container),
            ("on-primary-container", self.on_primary_container),
            ("inverse-primary", self.inverse_primary),
            ("secondary", self.secondary),
            ("on-secondary", self.on_secondary),
            ("secondary-container", self.secondary_container),
            ("on-secondary-container", self.on_secondary_container),
            ("tertiary", self.tertiary),
            ("on-tertiary", self.on_tertiary),
            ("tertiary-container", self.tertiary_container),
            ("on-tertiary-container", self.on_tertiary_container),
            ("error", self.error),
            ("on-error", self.on_error),
            ("error-container", self.error_container),
            ("on-error-container", self.on_error_container),
            ("surface", self.surface),
            ("surface-dim", self.surface_dim),
            ("surface-bright", self.surface_bright),
            ("surface-container-lowest", self.surface_container_lowest),
            ("surface-container-low", self.surface_container_low),
            ("surface-container", self.surface_container),
            ("surface-container-high", self.surface_container_high),
            ("surface-container-highest", self.surface_container_highest),
            ("on-surface", self.on_surface),
            ("on-surface-variant", self.on_surface_variant),
            ("outline", self.outline),
            ("outline-variant", self.outline_variant),
            ("inverse-surface", self.inverse_surface),
            ("inverse-on-surface", self.inverse_on_surface),
            ("scrim", self.scrim),
            ("shadow", self.shadow),
        ]
    }
}

fn argb(c: Rgb) -> u32 {
    0xFF00_0000 | (c.as_u32() & 0x00FF_FFFF)
}

fn roles_from(s: &Scheme) -> ColorRoles {
    ColorRoles {
        primary: argb(s.primary),
        on_primary: argb(s.on_primary),
        primary_container: argb(s.primary_container),
        on_primary_container: argb(s.on_primary_container),
        inverse_primary: argb(s.inverse_primary),
        secondary: argb(s.secondary),
        on_secondary: argb(s.on_secondary),
        secondary_container: argb(s.secondary_container),
        on_secondary_container: argb(s.on_secondary_container),
        tertiary: argb(s.tertiary),
        on_tertiary: argb(s.on_tertiary),
        tertiary_container: argb(s.tertiary_container),
        on_tertiary_container: argb(s.on_tertiary_container),
        error: argb(s.error),
        on_error: argb(s.on_error),
        error_container: argb(s.error_container),
        on_error_container: argb(s.on_error_container),
        surface: argb(s.surface),
        surface_dim: argb(s.surface_dim),
        surface_bright: argb(s.surface_bright),
        surface_container_lowest: argb(s.surface_container_lowest),
        surface_container_low: argb(s.surface_container_low),
        surface_container: argb(s.surface_container),
        surface_container_high: argb(s.surface_container_high),
        surface_container_highest: argb(s.surface_container_highest),
        on_surface: argb(s.on_surface),
        on_surface_variant: argb(s.on_surface_variant),
        outline: argb(s.outline),
        outline_variant: argb(s.outline_variant),
        inverse_surface: argb(s.inverse_surface),
        inverse_on_surface: argb(s.inverse_on_surface),
        scrim: argb(s.scrim),
        shadow: argb(s.shadow),
    }
}

fn variant(v: SchemeVariant) -> Variant {
    match v {
        SchemeVariant::TonalSpot => Variant::TonalSpot,
        SchemeVariant::Vibrant => Variant::Vibrant,
        SchemeVariant::Expressive => Variant::Expressive,
        SchemeVariant::Neutral => Variant::Neutral,
        SchemeVariant::Monochrome => Variant::Monochrome,
        SchemeVariant::Fidelity => Variant::Fidelity,
    }
}

/// Genera los roles de color M3 a partir de una semilla ARGB.
#[uniffi::export]
pub fn color_roles(seed_argb: u32, dark: bool, scheme: SchemeVariant, contrast: f64) -> ColorRoles {
    let theme = ThemeBuilder::with_source(Rgb::from_u32(seed_argb & 0x00FF_FFFF))
        .variant(variant(scheme))
        .contrast_level(contrast.clamp(-1.0, 1.0))
        .build();
    let s = if dark {
        &theme.schemes.dark
    } else {
        &theme.schemes.light
    };
    roles_from(s)
}

/// Resorte con masa unidad, en las mismas unidades que `spring()` de Compose.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SpringToken {
    pub damping_ratio: f32,
    pub stiffness: f32,
}

/// Resortes del esquema de movimiento M3 (espaciales y de efectos).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct MotionTokens {
    pub spatial_fast: SpringToken,
    pub spatial_default: SpringToken,
    pub spatial_slow: SpringToken,
    pub effects_fast: SpringToken,
    pub effects_default: SpringToken,
    pub effects_slow: SpringToken,
}

impl MotionTokens {
    pub fn entries(&self) -> [(&'static str, SpringToken); 6] {
        [
            ("spatial-fast", self.spatial_fast),
            ("spatial-default", self.spatial_default),
            ("spatial-slow", self.spatial_slow),
            ("effects-fast", self.effects_fast),
            ("effects-default", self.effects_default),
            ("effects-slow", self.effects_slow),
        ]
    }
}

const fn spring(damping_ratio: f32, stiffness: f32) -> SpringToken {
    SpringToken {
        damping_ratio,
        stiffness,
    }
}

/// Tokens de movimiento. Valores tomados de los tokens de M3 (esquemas
/// estándar y expresivo); no se han contrastado con la documentación oficial.
#[uniffi::export]
pub fn motion_tokens(style: MotionStyle) -> MotionTokens {
    let effects = (spring(1.0, 3800.0), spring(1.0, 1600.0), spring(1.0, 800.0));
    let (spatial_fast, spatial_default, spatial_slow) = match style {
        MotionStyle::Expressive => (spring(0.6, 800.0), spring(0.8, 380.0), spring(0.8, 200.0)),
        MotionStyle::Standard => (spring(0.9, 1400.0), spring(0.9, 700.0), spring(0.9, 300.0)),
    };
    MotionTokens {
        spatial_fast,
        spatial_default,
        spatial_slow,
        effects_fast: effects.0,
        effects_default: effects.1,
        effects_slow: effects.2,
    }
}

/// Posición (0 → 1) de un resorte en el instante `t` (s), partiendo en reposo.
pub fn spring_position(token: SpringToken, t: f64) -> f64 {
    let w0 = f64::from(token.stiffness).max(1e-6).sqrt();
    let z = f64::from(token.damping_ratio).max(0.0);
    if (z - 1.0).abs() < 1e-6 {
        1.0 - (-w0 * t).exp() * (1.0 + w0 * t)
    } else if z < 1.0 {
        let wd = w0 * (1.0 - z * z).sqrt();
        1.0 - (-z * w0 * t).exp() * ((wd * t).cos() + (z * w0 / wd) * (wd * t).sin())
    } else {
        let s = (z * z - 1.0).sqrt();
        let r1 = -w0 * (z - s);
        let r2 = -w0 * (z + s);
        // x(t) = 1 + A e^{r1 t} + B e^{r2 t}, con x(0)=0 y x'(0)=0.
        let a = r2 / (r1 - r2);
        let b = -r1 / (r1 - r2);
        1.0 + a * (r1 * t).exp() + b * (r2 * t).exp()
    }
}

/// Resorte convertido a CSS: función `linear()` y su duración.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct CssEasing {
    pub easing: String,
    pub duration_ms: u32,
}

/// Umbral de reposo: el resorte se da por parado a menos de 0,1 % del destino.
const SETTLE: f64 = 0.001;

/// Muestrea un resorte como `linear()` de CSS.
#[uniffi::export]
pub fn spring_css_easing(token: SpringToken) -> CssEasing {
    // Último instante en que el resorte está fuera del umbral (paso de 1 ms, máx. 5 s).
    let mut settle = 0.0;
    let mut t = 0.0;
    while t <= 5.0 {
        if (spring_position(token, t) - 1.0).abs() >= SETTLE {
            settle = t;
        }
        t += 0.001;
    }
    let duration = (settle + 0.001).max(0.016);
    let samples = 40;
    let mut easing = String::from("linear(0");
    for i in 1..samples {
        let x = spring_position(token, duration * f64::from(i) / f64::from(samples));
        let _ = write!(easing, ", {}", (x * 1000.0).round() / 1000.0);
    }
    easing.push_str(", 1)");
    CssEasing {
        easing,
        duration_ms: (duration * 1000.0).round() as u32,
    }
}

/// Hoja `:root { ... }` con colores (`--ib-color-*`) y resortes
/// (`--ib-spring-*` y `--ib-spring-*-ms`).
#[uniffi::export]
pub fn css_theme(roles: ColorRoles, motion: MotionTokens, dark: bool) -> String {
    let mut css = String::from(":root {\n");
    let _ = writeln!(
        css,
        "  color-scheme: {};",
        if dark { "dark" } else { "light" }
    );
    for (name, value) in roles.entries() {
        let _ = writeln!(css, "  --ib-color-{name}: #{:06x};", value & 0x00FF_FFFF);
    }
    for (name, token) in motion.entries() {
        let e = spring_css_easing(token);
        let _ = writeln!(css, "  --ib-spring-{name}: {};", e.easing);
        let _ = writeln!(css, "  --ib-spring-{name}-ms: {}ms;", e.duration_ms);
    }
    css.push('}');
    css
}
