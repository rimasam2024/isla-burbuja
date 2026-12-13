use isla_core::*;

fn key(w: u32, h: u32) -> ProfileKey {
    ProfileKey {
        width_px: w,
        height_px: h,
        orientation: Orientation::from_size(w, h),
        ..ProfileKey::default()
    }
}

fn profile(k: ProfileKey, width_dp: f32) -> Profile {
    Profile {
        key: k,
        placement: Placement {
            width_dp,
            ..Placement::default()
        },
        appearance: None,
    }
}

#[test]
fn default_round_trips_through_json() {
    let config = IslandConfig::default();
    let back = config_from_json(config_to_json(config.clone()).unwrap()).unwrap();
    assert_eq!(back, config);
}

#[test]
fn catalog_has_every_event_once_and_enabled() {
    let events = event_catalog_default();
    assert_eq!(events.len(), EventKind::ALL.len());
    assert!(events.iter().all(|e| e.enabled));
    let low = events
        .iter()
        .find(|e| e.kind == EventKind::BatteryLow)
        .unwrap();
    assert_eq!(low.threshold_percent, Some(5));
}

#[test]
fn v1_file_migrates_android_placements_into_profiles() {
    let json =
        r#"{"schema":1,"android":{"portrait":{"width_dp":150.0},"landscape":{"width_dp":90.0}}}"#;
    let config = config_from_json(json.into()).unwrap();
    assert_eq!(config.schema, CONFIG_SCHEMA);
    assert_eq!(config.profiles.len(), 2);
    assert_eq!(config.profiles[0].key.orientation, Orientation::Portrait);
    assert_eq!(config.profiles[0].placement.width_dp, 150.0);
    assert_eq!(config.profiles[1].key.orientation, Orientation::Landscape);
    assert_eq!(config.android.portrait.width_dp, 150.0);
    assert_eq!(config.events.len(), EventKind::ALL.len());
}

#[test]
fn v1_file_without_android_section_gets_no_profiles() {
    let config = config_from_json(r#"{"schema":1}"#.into()).unwrap();
    assert!(config.profiles.is_empty());
}

#[test]
fn export_keeps_platform_specific_keys() {
    let mut c = IslandConfig::default();
    c.haptics.intensity = HapticIntensity::Strong;
    c.visibility.hidden_apps = vec!["com.game.fullscreen".into()];
    let back = config_from_json(config_to_json(c.clone()).unwrap()).unwrap();
    assert_eq!(back.haptics.intensity, HapticIntensity::Strong);
    assert_eq!(back.visibility.hidden_apps, c.visibility.hidden_apps);
}

#[test]
fn resolve_returns_exact_profile() {
    let p = profile(key(1080, 2400), 140.0);
    let found = profile_resolve(
        vec![profile(key(720, 1600), 100.0), p.clone()],
        key(1080, 2400),
    );
    assert_eq!(found, p);
}

#[test]
fn resolve_derives_from_nearest_same_orientation() {
    let profiles = vec![
        profile(key(2400, 1080), 80.0),
        profile(key(720, 1600), 100.0),
        profile(key(1080, 2340), 140.0),
    ];
    let found = profile_resolve(profiles, key(1080, 2400));
    assert_eq!(found.key, key(1080, 2400));
    assert_eq!(found.placement.width_dp, 140.0);
}

#[test]
fn resolve_with_no_profiles_uses_defaults() {
    let found = profile_resolve(vec![], key(1080, 2400));
    assert_eq!(found.placement, Placement::default());
    assert_eq!(found.key, key(1080, 2400));
}

#[test]
fn resolve_ignores_other_platform() {
    let mut desktop = profile(key(1920, 1080), 300.0);
    desktop.key.platform = ProfilePlatform::Desktop;
    let found = profile_resolve(vec![desktop], key(1080, 2400));
    assert_eq!(found.placement, Placement::default());
}

#[test]
fn upsert_replaces_same_key_and_caps_total() {
    let mut profiles = profile_upsert(vec![], profile(key(1, 2), 100.0)).unwrap();
    profiles = profile_upsert(profiles, profile(key(1, 2), 120.0)).unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].placement.width_dp, 120.0);
    for i in 0..MAX_PROFILES as u32 {
        profiles = match profile_upsert(profiles, profile(key(10 + i, 5), 100.0)) {
            Ok(p) => p,
            Err(_) => return,
        };
    }
    panic!("debía rechazar al superar MAX_PROFILES");
}

#[test]
fn out_of_range_values_are_rejected() {
    type Mutation = Box<dyn Fn(&mut IslandConfig)>;
    let cases: Vec<Mutation> = vec![
        Box::new(|c| c.animation.duration_percent = 0),
        Box::new(|c| c.animation.duration_percent = 301),
        Box::new(|c| c.appearance.glow.intensity_percent = 101),
        Box::new(|c| c.appearance.border.width_dp = f32::NAN),
        Box::new(|c| c.events[0].content.variant = MAX_VARIANT + 1),
        Box::new(|c| c.events[0].content.speed_percent = 5),
        Box::new(|c| c.events[0].threshold_percent = Some(10)),
        Box::new(|c| {
            let i = c
                .events
                .iter()
                .position(|e| e.kind == EventKind::BatteryLow)
                .unwrap();
            c.events[i].threshold_percent = Some(0);
        }),
        Box::new(|c| c.events.push(EventConfig::new(EventKind::UsbConnected))),
        Box::new(|c| c.visibility.hidden_apps = vec!["a".into(), "a".into()]),
        Box::new(|c| c.visibility.hidden_apps = vec!["  ".into()]),
        Box::new(|c| {
            c.profiles = vec![profile(key(1, 2), 100.0), profile(key(1, 2), 90.0)];
        }),
        Box::new(|c| c.profiles = vec![profile(key(1, 2), 5.0)]),
    ];
    for (i, mutate) in cases.iter().enumerate() {
        let mut c = IslandConfig::default();
        mutate(&mut c);
        assert!(c.validate().is_err(), "caso {i} debía fallar");
    }
}

#[test]
fn old_file_without_new_sections_gets_defaults() {
    let config = config_from_json(r#"{"schema":2,"theme":{"mode":"dark"}}"#.into()).unwrap();
    assert_eq!(config.animation, AnimationConfig::default());
    assert_eq!(config.events, event_catalog_default());
}

#[test]
fn upsert_rejects_invalid_profile() {
    let mut bad = profile(key(1, 2), 100.0);
    bad.placement.width_dp = f32::NAN;
    assert!(profile_upsert(vec![], bad).is_err());
    let mut scale = profile(key(1, 2), 100.0);
    scale.key.scale_percent = 0;
    assert!(profile_upsert(vec![], scale).is_err());
}

#[test]
fn v1_null_placement_does_not_create_a_profile() {
    let json = r#"{"schema":1,"android":{"portrait":null}}"#;
    // `null` no es un Placement válido: se rechaza igual que antes de la migración.
    assert!(config_from_json(json.into()).is_err());
}

#[test]
fn empty_events_list_is_completed_with_the_catalog() {
    let config = config_from_json(
        r#"{"schema":2,"events":[{"kind":"usb_connected","enabled":false}]}"#.into(),
    )
    .unwrap();
    assert_eq!(config.events.len(), EventKind::ALL.len());
    let usb = config
        .events
        .iter()
        .find(|e| e.kind == EventKind::UsbConnected)
        .unwrap();
    assert!(!usb.enabled);
}

fn desktop_key(display: &str, w: u32, h: u32) -> ProfileKey {
    ProfileKey {
        platform: ProfilePlatform::Desktop,
        display_id: display.into(),
        ..key(w, h)
    }
}

#[test]
fn desktop_uses_legacy_offsets_until_a_profile_exists() {
    let mut c = IslandConfig::default();
    c.desktop.offset_x = 7.0;
    c.desktop.offset_y = 3.0;
    assert_eq!(
        desktop_offsets(&c, &desktop_key("A", 1920, 1080)),
        (7.0, 3.0)
    );
}

#[test]
fn desktop_offsets_are_saved_per_monitor_and_derived_for_new_ones() {
    let mut c = IslandConfig::default();
    let a = desktop_key("A", 1920, 1080);
    set_desktop_offsets(&mut c, a.clone(), 12.0, 5.0).unwrap();
    assert_eq!(desktop_offsets(&c, &a), (12.0, 5.0));
    let b = desktop_key("B", 2560, 1440);
    set_desktop_offsets(&mut c, b.clone(), -20.0, 0.0).unwrap();
    assert_eq!(desktop_offsets(&c, &a), (12.0, 5.0));
    assert_eq!(desktop_offsets(&c, &b), (-20.0, 0.0));
    assert_eq!(c.profiles.len(), 2);
    // Un monitor desconocido hereda el del mismo nombre/orientación más cercano.
    let new = desktop_key("A", 1920, 1200);
    assert_eq!(desktop_offsets(&c, &new), (12.0, 5.0));
    assert!(c.validate().is_ok());
}

#[test]
fn desktop_offsets_reject_invalid_values_and_keep_config() {
    let mut c = IslandConfig::default();
    let a = desktop_key("A", 1920, 1080);
    assert!(set_desktop_offsets(&mut c, a.clone(), f64::NAN, 0.0).is_err());
    assert!(set_desktop_offsets(&mut c, a, 5000.0, 0.0).is_err());
    assert!(c.profiles.is_empty());
}

mod system_events {
    use isla_core::*;

    fn sys(kind: SystemKind, on: bool, value: Option<f32>) -> IslandEvent {
        IslandEvent::System {
            kind,
            on,
            value,
            label: None,
        }
    }

    #[test]
    fn disabled_event_is_not_shown() {
        let mut events = event_catalog_default();
        events
            .iter_mut()
            .find(|e| e.kind == EventKind::WifiConnected)
            .unwrap()
            .enabled = false;
        assert!(!system_event_allowed(&events, SystemKind::Wifi, true, None));
        assert!(system_event_allowed(&events, SystemKind::Wifi, false, None));
    }

    #[test]
    fn battery_uses_threshold() {
        let events = event_catalog_default(); // umbral 5 %
        assert!(system_event_allowed(
            &events,
            SystemKind::Battery,
            true,
            Some(5.0)
        ));
        assert!(!system_event_allowed(
            &events,
            SystemKind::Battery,
            true,
            Some(40.0)
        ));
    }

    #[test]
    fn unconfigurable_changes_pass() {
        let events = event_catalog_default();
        assert!(system_event_allowed(
            &events,
            SystemKind::Microphone,
            false,
            None
        ));
        assert!(system_event_allowed(&[], SystemKind::Wifi, true, None));
    }

    #[test]
    fn engine_drops_disabled_and_removes_card() {
        let mut engine = Engine::new(BehaviorConfig::default());
        engine.push_event(sys(SystemKind::Wifi, true, None), 0);
        assert_eq!(engine.items().len(), 1);
        let mut events = event_catalog_default();
        events
            .iter_mut()
            .find(|e| e.kind == EventKind::WifiConnected)
            .unwrap()
            .enabled = false;
        engine.set_events(events, 1);
        engine.push_event(sys(SystemKind::Wifi, true, None), 2);
        assert!(engine.items().is_empty());
    }
}

#[test]
fn system_item_carries_event_look() {
    use isla_core::*;
    let mut engine = Engine::new(BehaviorConfig::default());
    let mut events = event_catalog_default();
    events
        .iter_mut()
        .find(|e| e.kind == EventKind::WifiConnected)
        .unwrap()
        .icon
        .shape = IconShape::Circle;
    engine.set_events(events, 0);
    engine.push_event(
        IslandEvent::System {
            kind: SystemKind::Wifi,
            on: true,
            value: None,
            label: None,
        },
        1,
    );
    let look = engine.items()[0].look.clone().expect("look");
    assert_eq!(look.kind, EventKind::WifiConnected);
    assert_eq!(look.icon.shape, IconShape::Circle);
}

#[test]
fn every_event_kind_but_peripheral_battery_has_a_source() {
    use isla_core::*;
    let kinds = [
        SystemKind::Battery,
        SystemKind::Charging,
        SystemKind::Bluetooth,
        SystemKind::Usb,
        SystemKind::Wifi,
        SystemKind::Location,
        SystemKind::PowerSaver,
        SystemKind::Unlock,
        SystemKind::Microphone,
        SystemKind::Camera,
        SystemKind::Hotspot,
        SystemKind::Vpn,
        SystemKind::Headphones,
        SystemKind::SoundMode,
        SystemKind::Dnd,
        SystemKind::AdaptiveBrightness,
        SystemKind::DarkTheme,
        SystemKind::AutoRotate,
    ];
    let mapped: Vec<EventKind> = kinds
        .iter()
        .flat_map(|k| [event_kind_for(*k, true), event_kind_for(*k, false)])
        .flatten()
        .collect();
    for kind in EventKind::ALL {
        if kind != EventKind::PeripheralBattery {
            assert!(mapped.contains(&kind), "sin origen: {kind:?}");
        }
    }
}

#[test]
fn sample_event_passes_the_gate_for_enabled_events() {
    use isla_core::*;
    let events = event_catalog_default();
    for kind in EventKind::ALL {
        match event_sample(kind, Some(5)) {
            Some(IslandEvent::System {
                kind: k, on, value, ..
            }) => {
                assert!(
                    system_event_allowed(&events, k, on, value),
                    "{kind:?} no pasa el filtro"
                );
                assert_eq!(event_kind_for(k, on), Some(kind));
            }
            Some(_) => panic!("{kind:?}: no es un evento del sistema"),
            None => assert_eq!(kind, EventKind::PeripheralBattery),
        }
    }
}

#[test]
fn island_visibility_rules() {
    use isla_core::*;
    let mut v = VisibilityConfig::default();
    assert!(island_visible(v.clone(), None, false));
    assert!(!v.lock_screen);
    assert!(!island_visible(v.clone(), Some("com.x".into()), true));
    assert!(!island_visible(v.clone(), None, true));
    v.lock_screen = true;
    assert!(island_visible(v.clone(), None, true));
    v.lock_screen = false;
    assert!(island_visible(v.clone(), None, false));
    v.hidden_apps = vec!["com.juego".into()];
    assert!(!island_visible(v.clone(), Some("com.juego".into()), false));
    assert!(island_visible(v, Some("com.otro".into()), false));
}
