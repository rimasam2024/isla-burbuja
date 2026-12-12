use isla_core::*;

fn engine() -> Engine {
    Engine::new(BehaviorConfig::default())
}

fn media(playing: bool) -> IslandEvent {
    IslandEvent::Media {
        app: "Spotify".into(),
        title: "Canción".into(),
        artist: None,
        playing,
        position_ms: 0,
        duration_ms: 200_000,
    }
}

fn notification(id: &str) -> IslandEvent {
    IslandEvent::Notification {
        id: id.into(),
        app: "Telegram".into(),
        title: "Ana".into(),
        body: "¿Vienes?".into(),
        can_reply: true,
    }
}

fn call(state: CallState) -> IslandEvent {
    IslandEvent::Call {
        id: "c1".into(),
        caller: "Mamá".into(),
        state,
    }
}

#[test]
fn idle_sin_eventos() {
    let e = engine();
    assert_eq!(e.mode(), IslandMode::Idle);
    let s = e.snapshot(0);
    assert_eq!(s.mode, IslandMode::Idle);
    assert!(s.current.is_none());
    assert!(s.next_deadline_ms.is_none());
}

#[test]
fn media_playing_pasa_a_compact() {
    let mut e = engine();
    let s = e.push_event(media(true), 0);
    assert_eq!(s.mode, IslandMode::Compact);
    assert_eq!(s.current.expect("hay tarjeta").slot, Slot::Media);
}

#[test]
fn hover_entra_a_expanded_y_sale_a_compact() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.input(UserInput::HoverEnter, 1);
    assert_eq!(s.mode, IslandMode::Expanded);
    let s = e.input(UserInput::HoverLeave, 2);
    assert_eq!(s.mode, IslandMode::Compact);
}

#[test]
fn tap_alterna_expanded_compact() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.input(UserInput::Tap, 1);
    assert_eq!(s.mode, IslandMode::Expanded);
    let s = e.input(UserInput::Tap, 2);
    assert_eq!(s.mode, IslandMode::Compact);
}

#[test]
fn llamada_ringing_gana_a_multimedia_y_expande() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.push_event(call(CallState::Ringing), 1);
    assert_eq!(s.mode, IslandMode::Expanded);
    assert_eq!(s.current.expect("hay tarjeta").slot, Slot::Call);
}

#[test]
fn call_ended_quita_la_llamada() {
    let mut e = engine();
    e.push_event(media(true), 0);
    e.push_event(call(CallState::Ringing), 1);
    let s = e.push_event(call(CallState::Ended), 2);
    assert!(e.items().iter().all(|item| item.slot != Slot::Call));
    let current = s.current.expect("queda la multimedia");
    assert_eq!(current.id, "media:Spotify");
}

#[test]
fn notificacion_caduca_y_vuelve_la_multimedia() {
    let mut e = engine();
    e.push_event(media(true), 0);
    e.push_event(notification("n1"), 0);
    let s = e.snapshot(0);
    assert_eq!(
        s.current.expect("hay notificación").slot,
        Slot::Notification
    );
    let s = e.tick(4_000);
    let current = s.current.expect("vuelve la multimedia");
    assert_eq!(current.id, "media:Spotify");
    assert_eq!(s.mode, IslandMode::Compact);
}

#[test]
fn next_deadline_es_el_minimo() {
    let mut e = engine();
    e.push_event(media(true), 0);
    e.push_event(notification("n1"), 0);
    // Notificación caduca a los 4 000 ms; el settle sería a los 8 000 ms.
    assert_eq!(e.snapshot(0).next_deadline_ms, Some(4_000));
}

#[test]
fn settle_pasa_a_mini_y_nuevo_elemento_vuelve_a_compact() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.tick(8_000);
    assert_eq!(s.mode, IslandMode::Mini);
    let s = e.push_event(notification("n1"), 8_001);
    assert_eq!(s.mode, IslandMode::Compact);
    assert_eq!(
        s.current.expect("hay notificación").slot,
        Slot::Notification
    );
}

#[test]
fn dismiss_del_usuario_quita_tarjeta_actual() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.input(UserInput::Dismiss, 1);
    assert!(s.current.is_none());
    assert_eq!(s.mode, IslandMode::Idle);
    assert!(e.items().is_empty());
}

#[test]
fn dismiss_del_usuario_no_quita_una_llamada() {
    let mut e = engine();
    e.push_event(call(CallState::Ringing), 0);
    let s = e.input(UserInput::Dismiss, 1);
    let current = s.current.expect("la llamada sigue");
    assert_eq!(current.slot, Slot::Call);
    assert_eq!(s.mode, IslandMode::Expanded);
}

#[test]
fn dismiss_por_source_id_quita_la_tarjeta() {
    let mut e = engine();
    e.push_event(notification("n1"), 0);
    let s = e.push_event(IslandEvent::Dismiss { id: "n1".into() }, 1);
    assert!(s.current.is_none());
    assert!(e.items().is_empty());
}

#[test]
fn provider_critical_gana_a_multimedia() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let card = Card {
        id: "comidas:hoy".into(),
        provider: "comidas".into(),
        priority: Priority::Critical,
        title: "Hoy comes lentejas".into(),
        subtitle: None,
        icon: None,
        progress: None,
        actions: Vec::new(),
        expires_at_ms: None,
    };
    let s = e.push_event(IslandEvent::Provider { card }, 1);
    assert_eq!(s.current.expect("hay tarjeta").id, "comidas:hoy");
}

#[test]
fn progress_done_caduca_tras_progress_done_ms() {
    let mut e = engine();
    let progress = IslandEvent::Progress {
        id: "p1".into(),
        label: "archivo.zip".into(),
        fraction: 1.0,
        done: true,
    };
    e.push_event(progress, 0);
    let s = e.tick(1_999);
    assert_eq!(s.current.expect("aún visible").slot, Slot::Progress);
    let s = e.tick(2_000);
    assert!(s.current.is_none());
    assert_eq!(s.mode, IslandMode::Idle);
}

#[test]
fn media_en_pausa_cede_ante_progress() {
    let mut e = engine();
    e.push_event(media(false), 0);
    let progress = IslandEvent::Progress {
        id: "p1".into(),
        label: "archivo.zip".into(),
        fraction: 0.25,
        done: false,
    };
    let s = e.push_event(progress, 1);
    let current = s.current.expect("hay tarjeta");
    assert_eq!(current.slot, Slot::Progress);
    assert_eq!(current.source_id, "p1");
}

#[test]
fn aviso_de_sistema_se_ve_sobre_multimedia_y_caduca() {
    let mut e = engine();
    e.push_event(media(true), 0);
    let s = e.push_event(
        IslandEvent::System {
            kind: SystemKind::Bluetooth,
            on: true,
            value: None,
            label: Some("Auriculares".into()),
        },
        1_000,
    );
    assert!(matches!(
        s.current.as_ref().map(|i| &i.event),
        Some(IslandEvent::System { .. })
    ));
    let s = e.tick(1_000 + BehaviorConfig::default().system_ms);
    assert!(matches!(
        s.current.as_ref().map(|i| &i.event),
        Some(IslandEvent::Media { .. })
    ));
}

#[test]
fn aviso_de_sistema_se_ve_sobre_multimedia_en_pausa() {
    let mut e = engine();
    e.push_event(media(false), 0);
    let s = e.push_event(
        IslandEvent::System {
            kind: SystemKind::Usb,
            on: true,
            value: None,
            label: None,
        },
        500,
    );
    assert!(matches!(
        s.current.as_ref().map(|i| &i.event),
        Some(IslandEvent::System { .. })
    ));
}

#[test]
fn flechas_recorren_las_tarjetas_activas() {
    let mut e = engine();
    e.push_event(media(true), 0);
    e.push_event(
        IslandEvent::Media {
            app: "Chrome".into(),
            title: "Vídeo".into(),
            artist: None,
            playing: false,
            position_ms: 0,
            duration_ms: 0,
        },
        10,
    );
    let first = e.snapshot(10).current.unwrap().id;
    let s = e.input(UserInput::Next, 20);
    let second = s.current.unwrap().id;
    assert_ne!(first, second);
    let s = e.input(UserInput::Next, 30);
    assert_eq!(s.current.unwrap().id, first);
    let s = e.input(UserInput::Previous, 40);
    assert_eq!(s.current.unwrap().id, second);
}

#[test]
fn cada_fuente_tiene_su_pestana_y_se_puede_elegir() {
    let mut e = engine();
    e.push_event(media(true), 0);
    e.push_event(
        IslandEvent::System {
            kind: SystemKind::Microphone,
            on: true,
            value: None,
            label: Some("Discord.exe".into()),
        },
        10,
    );
    let s = e.snapshot(10);
    assert_eq!(s.tabs.len(), 2);
    assert!(s.tabs.iter().any(|t| t.label == "Micro"));
    let mic = s
        .tabs
        .iter()
        .find(|t| t.label == "Micro")
        .unwrap()
        .id
        .clone();
    let s = e.select(&mic, 20);
    assert_eq!(s.current.unwrap().id, mic);
    // El micrófono no caduca mientras siga en uso.
    let s = e.tick(60_000);
    assert!(s.tabs.iter().any(|t| t.label == "Micro"));
    // Al liberarse, su pestaña desaparece.
    let s = e.push_event(
        IslandEvent::System {
            kind: SystemKind::Microphone,
            on: false,
            value: None,
            label: None,
        },
        61_000,
    );
    assert!(!s.tabs.iter().any(|t| t.label == "Micro"));
}
