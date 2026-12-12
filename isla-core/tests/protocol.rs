use isla_core::*;

fn sample_card() -> Card {
    Card {
        id: "comidas:hoy".into(),
        provider: "comidas".into(),
        priority: Priority::Normal,
        title: "Hoy comes lentejas".into(),
        subtitle: Some("Descongelar pollo".into()),
        icon: None,
        progress: Some(0.5),
        actions: vec![CardAction {
            id: "done".into(),
            label: "Hecho".into(),
            icon: None,
        }],
        expires_at_ms: None,
    }
}

fn all_events() -> Vec<IslandEvent> {
    vec![
        IslandEvent::Media {
            app: "Spotify".into(),
            title: "Canción".into(),
            artist: Some("Artista".into()),
            playing: true,
            position_ms: 1_000,
            duration_ms: 200_000,
        },
        IslandEvent::Notification {
            id: "n1".into(),
            app: "Telegram".into(),
            title: "Ana".into(),
            body: "¿Vienes?".into(),
            can_reply: true,
        },
        IslandEvent::Progress {
            id: "d1".into(),
            label: "archivo.zip".into(),
            fraction: 0.25,
            done: false,
        },
        IslandEvent::Call {
            id: "c1".into(),
            caller: "Mamá".into(),
            state: CallState::Ringing,
        },
        IslandEvent::System {
            kind: SystemKind::Battery,
            on: true,
            value: Some(80.0),
            label: None,
        },
        IslandEvent::Provider {
            card: sample_card(),
        },
        IslandEvent::Dismiss { id: "n1".into() },
    ]
}

#[test]
fn roundtrip_every_event() {
    for ev in all_events() {
        let env = Envelope::new("pc", 42, ev);
        let json = encode_envelope(env.clone()).unwrap();
        assert_eq!(decode_envelope(json).unwrap(), env);
    }
}

#[test]
fn json_shape_is_stable() {
    let env = Envelope::new("movil", 7, IslandEvent::Dismiss { id: "x".into() });
    assert_eq!(
        encode_envelope(env).unwrap(),
        r#"{"v":1,"device":"movil","ts_ms":7,"event":{"type":"dismiss","id":"x"}}"#
    );
}

#[test]
fn optional_fields_can_be_omitted() {
    let json = r#"{"v":1,"device":"pc","ts_ms":1,"event":{"type":"provider","card":
        {"id":"a","provider":"p","priority":"high","title":"T"}}}"#;
    let env = decode_envelope(json.into()).unwrap();
    match env.event {
        IslandEvent::Provider { card } => {
            assert!(card.actions.is_empty());
            assert_eq!(card.priority, Priority::High);
        }
        _ => panic!("tipo inesperado"),
    }
}

#[test]
fn rejects_other_versions() {
    let json = r#"{"v":2,"device":"pc","ts_ms":1,"event":{"type":"dismiss","id":"x"}}"#;
    assert!(matches!(
        decode_envelope(json.into()),
        Err(CoreError::UnsupportedVersion { found: 2, .. })
    ));
}

#[test]
fn rejects_out_of_range_progress() {
    for bad in [1.5_f32, -0.1, f32::NAN] {
        let ev = IslandEvent::Progress {
            id: "d".into(),
            label: "x".into(),
            fraction: bad,
            done: false,
        };
        assert!(matches!(
            encode_envelope(Envelope::new("pc", 1, ev)),
            Err(CoreError::OutOfRange { .. })
        ));
    }
}

#[test]
fn rejects_garbage() {
    assert!(matches!(
        decode_envelope("{no".into()),
        Err(CoreError::InvalidJson { .. })
    ));
    let unknown = r#"{"v":1,"device":"pc","ts_ms":1,"event":{"type":"teleport"}}"#;
    assert!(matches!(
        decode_envelope(unknown.into()),
        Err(CoreError::InvalidJson { .. })
    ));
}

#[test]
fn priority_order() {
    assert!(
        Priority::Critical > Priority::High
            && Priority::High > Priority::Normal
            && Priority::Normal > Priority::Low
    );
}

#[test]
fn ffi_helpers() {
    assert_eq!(protocol_version(), 1);
    assert!(core_hello("Sami".into()).contains("Sami"));
}
