use isla_core::*;

fn all_tokens() -> Vec<SpringToken> {
    let styles = [MotionStyle::Expressive, MotionStyle::Standard];
    styles
        .into_iter()
        .flat_map(|style| motion_tokens(style).entries())
        .map(|(_, token)| token)
        .collect()
}

#[test]
fn colores_opacos_y_distintos_en_claro_y_oscuro() {
    let light = color_roles(0xFF67_50A4, false, SchemeVariant::TonalSpot, 0.0);
    let dark = color_roles(0xFF67_50A4, true, SchemeVariant::TonalSpot, 0.0);
    for (_, value) in light.entries() {
        assert_eq!(value >> 24, 0xFF, "el color claro debe ser opaco");
    }
    for (_, value) in dark.entries() {
        assert_eq!(value >> 24, 0xFF, "el color oscuro debe ser opaco");
    }
    assert_ne!(light.primary, dark.primary);
    assert_ne!(light.surface, dark.surface);
}

#[test]
fn spring_position_empieza_en_cero_y_tiende_a_uno() {
    for token in all_tokens() {
        assert!(
            spring_position(token, 0.0).abs() < 1e-9,
            "en t=0 la posición debe ser 0"
        );
        assert!(
            (spring_position(token, 10.0) - 1.0).abs() < 1e-3,
            "con t grande la posición debe tender a 1"
        );
    }
}

#[test]
fn spring_css_easing_formato_y_duracion() {
    for token in all_tokens() {
        let easing = spring_css_easing(token);
        assert!(
            easing.easing.starts_with("linear(0"),
            "easing inesperado: {}",
            easing.easing
        );
        assert!(
            easing.easing.ends_with(", 1)"),
            "easing inesperado: {}",
            easing.easing
        );
        assert!(
            (50..=2_000).contains(&easing.duration_ms),
            "duración fuera de rango: {}",
            easing.duration_ms
        );
    }
}

#[test]
fn resorte_con_damping_bajo_sobrepasa_uno() {
    let token = SpringToken {
        damping_ratio: 0.6,
        stiffness: 800.0,
    };
    let overshoot = (0..=2_000)
        .map(|i| spring_position(token, f64::from(i) * 0.001))
        .any(|x| x > 1.0 + 1e-6);
    assert!(overshoot, "un resorte con damping 0.6 debe sobrepasar 1");
}

#[test]
fn css_theme_contiene_variables_esperadas() {
    let roles = color_roles(0xFF67_50A4, false, SchemeVariant::TonalSpot, 0.0);
    let motion = motion_tokens(MotionStyle::Expressive);
    let css = css_theme(roles, motion, false);
    assert!(css.contains("--ib-color-primary: "));
    assert!(css.contains("--ib-spring-spatial-default-ms: "));
}
