use isla_core::*;

fn anim(f: impl FnOnce(&mut AnimationConfig)) -> AnimationConfig {
    let mut a = AnimationConfig::default();
    f(&mut a);
    a
}

fn base() -> SpringToken {
    motion_tokens(MotionStyle::Expressive).spatial_default
}

#[test]
fn bounce_levels_reduce_damping_in_order() {
    let d = |b| animation_spring(base(), anim(|a| a.bounce = b)).damping_ratio;
    assert_eq!(d(BounceLevel::None), 1.0);
    assert_eq!(d(BounceLevel::Normal), base().damping_ratio);
    assert!(d(BounceLevel::Normal) > d(BounceLevel::High));
    assert!(d(BounceLevel::High) > d(BounceLevel::Max));
}

#[test]
fn longer_duration_means_slower_spring() {
    let ms = |p| {
        spring_css_easing(animation_spring(base(), anim(|a| a.duration_percent = p))).duration_ms
    };
    assert!(ms(50) < ms(100));
    assert!(ms(100) < ms(200));
}

#[test]
fn robot_is_stiffer_and_bounces_less_than_fruit() {
    let fruit = animation_spring(base(), anim(|a| a.expansion = ExpansionStyle::Fruit));
    let robot = animation_spring(base(), anim(|a| a.expansion = ExpansionStyle::Robot));
    assert!(robot.stiffness > fruit.stiffness);
    assert!(robot.damping_ratio > fruit.damping_ratio);
}

#[test]
fn reduce_removes_bounce_and_speeds_up() {
    let normal = animation_spring(base(), AnimationConfig::default());
    let reduced = animation_spring(base(), anim(|a| a.reduce = true));
    assert_eq!(reduced.damping_ratio, 1.0);
    assert!(reduced.stiffness > normal.stiffness);
}

#[test]
fn default_animation_keeps_the_m3_token() {
    assert_eq!(animation_spring(base(), AnimationConfig::default()), base());
}

#[test]
fn animated_motion_changes_spatial_but_not_effects_by_default() {
    let m = animated_motion(
        MotionStyle::Expressive,
        anim(|a| a.bounce = BounceLevel::Max),
    );
    let b = motion_tokens(MotionStyle::Expressive);
    assert_ne!(m.spatial_default, b.spatial_default);
    assert_eq!(m.effects_default, b.effects_default);
}

#[test]
fn css_look_uses_custom_colors_by_mode_and_theme_vars_for_system() {
    let mut a = AppearanceConfig {
        background: DayNightColor {
            source: ColorSource::Custom,
            day_argb: 0xFFFF_FFFF,
            night_argb: 0x8000_0000,
        },
        ..AppearanceConfig::default()
    };
    let day = css_look(a.clone(), AnimationConfig::default(), false);
    let night = css_look(a.clone(), AnimationConfig::default(), true);
    assert!(day.contains("--ib-bg: rgba(255, 255, 255, 1);"));
    assert!(night.contains("--ib-bg: rgba(0, 0, 0, 0.502);"));
    a.background.source = ColorSource::System;
    assert!(css_look(a, AnimationConfig::default(), false)
        .contains("--ib-bg: var(--ib-color-surface-container);"));
}

#[test]
fn css_look_combines_shadow_and_glow_or_none() {
    let mut a = AppearanceConfig::default();
    a.shadow.enabled = false;
    a.glow.enabled = false;
    assert!(
        css_look(a.clone(), AnimationConfig::default(), false).contains("--ib-box-shadow: none;")
    );
    a.shadow.enabled = true;
    a.glow.enabled = true;
    let css = css_look(a, anim(|x| x.reduce = true), false);
    assert!(css.contains("--ib-box-shadow: 0 3px 12px"));
    assert!(css.contains(", 0 0 12px 3px"));
    assert!(css.contains("--ib-reduce: 1;"));
}

#[test]
fn css_look_surface_modes() {
    let mut a = AppearanceConfig::default();
    let css = css_look(a.clone(), AnimationConfig::default(), false);
    assert!(css.contains("--ib-bg: var(--ib-color-surface-container);"));
    assert!(css.contains("--ib-text-shadow: none;"));
    a.surface = SurfaceConfig {
        mode: SurfaceMode::Translucent,
        opacity_percent: 55,
    };
    assert!(
        css_look(a.clone(), AnimationConfig::default(), false).contains(
            "--ib-bg: color-mix(in srgb, var(--ib-color-surface-container) 55%, transparent);"
        )
    );
    a.surface.mode = SurfaceMode::Transparent;
    let css = css_look(a, AnimationConfig::default(), false);
    assert!(css.contains("--ib-bg: transparent;"));
    assert!(!css.contains("--ib-text-shadow: none;"));
}
