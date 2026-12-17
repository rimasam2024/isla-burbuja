//! Aspecto de la isla a partir del esquema de la Fase 2b: resortes ajustados
//! por la configuración de animación y variables CSS de la apariencia.

use std::fmt::Write;

use crate::config::{ColorSource, MotionStyle};
use crate::schema::{
    AnimationConfig, AppearanceConfig, BounceLevel, DayNightColor, ExpansionStyle, SurfaceMode,
    TouchEffect,
};
use crate::theme::{motion_tokens, MotionTokens, SpringToken};

/// Resorte base modificado por el estilo de expansión, el rebote, la duración
/// y «Disminuir animaciones».
///
/// - Rebote: Ninguno = sin oscilación; Normal conserva el del token M3;
///   Alto y Máx. lo aumentan.
/// - «Robot»: más rígido y con menos rebote que «Fruta».
/// - Duración (25 % a 300 %): escala el tiempo del resorte (la rigidez se
///   divide por el cuadrado del factor).
/// - Disminuir animaciones: sin rebote y mucho más rápido.
#[uniffi::export]
pub fn animation_spring(base: SpringToken, animation: AnimationConfig) -> SpringToken {
    let mut damping = match animation.bounce {
        BounceLevel::None => 1.0,
        BounceLevel::Normal => base.damping_ratio,
        BounceLevel::High => 0.55,
        BounceLevel::Max => 0.35,
    };
    let mut stiffness = base.stiffness;
    if animation.expansion == ExpansionStyle::Robot {
        damping = (damping + 1.0) / 2.0;
        stiffness *= 1.5;
    }
    let factor = (animation.duration_percent.clamp(25, 300) as f32) / 100.0;
    stiffness /= factor * factor;
    if animation.reduce {
        damping = 1.0;
        stiffness *= 4.0;
    }
    SpringToken {
        damping_ratio: damping.clamp(0.2, 1.0),
        stiffness: stiffness.clamp(20.0, 100_000.0),
    }
}

/// Tokens de movimiento con la animación configurada aplicada a los resortes
/// espaciales (los de efectos solo cambian al disminuir animaciones).
#[uniffi::export]
pub fn animated_motion(style: MotionStyle, animation: AnimationConfig) -> MotionTokens {
    let base = motion_tokens(style);
    let effects_animation = AnimationConfig {
        expansion: ExpansionStyle::Fruit,
        bounce: BounceLevel::Normal,
        duration_percent: 100,
        reduce: animation.reduce,
    };
    MotionTokens {
        spatial_fast: animation_spring(base.spatial_fast, animation.clone()),
        spatial_default: animation_spring(base.spatial_default, animation.clone()),
        spatial_slow: animation_spring(base.spatial_slow, animation.clone()),
        effects_fast: animation_spring(base.effects_fast, effects_animation.clone()),
        effects_default: animation_spring(base.effects_default, effects_animation.clone()),
        effects_slow: animation_spring(base.effects_slow, effects_animation),
    }
}

fn rgba(argb: u32) -> String {
    let a = f64::from(argb >> 24) / 255.0;
    format!(
        "rgba({}, {}, {}, {})",
        (argb >> 16) & 0xFF,
        (argb >> 8) & 0xFF,
        argb & 0xFF,
        (a * 1000.0).round() / 1000.0
    )
}

/// Color CSS de un par día/noche: el propio, o la variable del tema si es «Sistema».
fn day_night_css(color: &DayNightColor, dark: bool, system_var: &str) -> String {
    match color.source {
        ColorSource::System => format!("var({system_var})"),
        ColorSource::Custom => rgba(if dark {
            color.night_argb
        } else {
            color.day_argb
        }),
    }
}

/// Variables CSS de la apariencia y la animación (`--ib-bg`, `--ib-border-*`,
/// `--ib-box-shadow`, `--ib-cutout-gradient`, `--ib-touch`, `--ib-reduce`).
/// Se añaden a la hoja de `css_theme`.
#[uniffi::export]
pub fn css_look(appearance: AppearanceConfig, animation: AnimationConfig, dark: bool) -> String {
    let mut css = String::from(":root {\n");
    let solid = day_night_css(&appearance.background, dark, "--ib-color-surface-container");
    let (bg, text_shadow) = match appearance.surface.mode {
        SurfaceMode::Solid => (solid, "none".to_string()),
        SurfaceMode::Translucent => (
            format!(
                "color-mix(in srgb, {solid} {}%, transparent)",
                appearance.surface.opacity_percent
            ),
            "none".to_string(),
        ),
        SurfaceMode::Transparent => (
            "transparent".to_string(),
            "0 1px 3px rgba(0, 0, 0, 0.75), 0 0 10px rgba(0, 0, 0, 0.45)".to_string(),
        ),
    };
    let _ = writeln!(css, "  --ib-bg: {bg};");
    let _ = writeln!(css, "  --ib-text-shadow: {text_shadow};");
    let sheen = if appearance.surface.mode == SurfaceMode::Transparent {
        "none"
    } else {
        "linear-gradient(180deg, color-mix(in srgb, var(--ib-color-on-surface) 7%, transparent), transparent 46%)"
    };
    let _ = writeln!(css, "  --ib-sheen: {sheen};");
    let border = &appearance.border;
    let _ = writeln!(
        css,
        "  --ib-border-width: {}px;",
        if border.enabled { border.width_dp } else { 0.0 }
    );
    let _ = writeln!(
        css,
        "  --ib-border-color: {};",
        day_night_css(&border.color, dark, "--ib-color-outline")
    );
    let mut shadows = Vec::new();
    if appearance.shadow.enabled {
        let e = appearance.shadow.elevation_dp;
        shadows.push(format!(
            "0 {}px {}px {}",
            e / 2.0,
            e * 2.0,
            rgba(appearance.shadow.color_argb)
        ));
    }
    let glow = &appearance.glow;
    if glow.enabled {
        let color = match glow.color.source {
            ColorSource::System => format!(
                "color-mix(in srgb, var(--ib-color-primary) {}%, transparent)",
                glow.intensity_percent
            ),
            ColorSource::Custom => {
                let argb = if dark {
                    glow.color.night_argb
                } else {
                    glow.color.day_argb
                };
                let alpha = f64::from(argb >> 24) * f64::from(glow.intensity_percent) / 100.0;
                rgba((argb & 0x00FF_FFFF) | ((alpha.round() as u32) << 24))
            }
        };
        shadows.push(format!(
            "0 0 {}px {}px {}",
            glow.radius_dp,
            glow.radius_dp / 4.0,
            color
        ));
    }
    let _ = writeln!(
        css,
        "  --ib-box-shadow: {};",
        if shadows.is_empty() {
            "none".into()
        } else {
            shadows.join(", ")
        }
    );
    let gradient = &appearance.cutout_gradient;
    let _ = writeln!(
        css,
        "  --ib-cutout-gradient: {};",
        if gradient.enabled {
            format!(
                "linear-gradient(to bottom, rgba(0, 0, 0, {}) 0%, transparent 60%)",
                f64::from(gradient.strength_percent) / 100.0
            )
        } else {
            "none".into()
        }
    );
    let touch = match appearance.touch_effect {
        TouchEffect::None => "none",
        TouchEffect::Ripple => "ripple",
        TouchEffect::Pulse => "pulse",
        TouchEffect::Glow => "glow",
    };
    let _ = writeln!(css, "  --ib-touch: {touch};");
    let _ = writeln!(css, "  --ib-reduce: {};", u8::from(animation.reduce));
    css.push('}');
    css
}
