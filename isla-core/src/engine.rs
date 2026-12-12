//! Motor de la isla: scheduler de tarjetas + máquina de estados.
//!
//! Es puro y basado en eventos: no lleva reloj propio ni hilos. Cada llamada
//! recibe `now_ms` y devuelve una instantánea con `next_deadline_ms`; la capa
//! nativa programa un único temporizador para ese instante y llama a `tick`.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::config::BehaviorConfig;
use crate::protocol::{CallState, IslandEvent, Priority, SystemKind};
use crate::schema::{system_event_allowed, system_event_config, EventConfig};

/// Modo visual de la isla, de menor a mayor tamaño.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum IslandMode {
    /// Sin contenido: solo la forma base (o nada).
    Idle,
    /// Contenido presente, reducido a un indicador.
    Mini,
    /// Contenido en una línea (icono + texto corto).
    Compact,
    /// Tarjeta completa con acciones.
    Expanded,
}

/// Categoría de una tarjeta. El orden de declaración es el de prioridad
/// (la última gana): llamada > asistente > notificación > multimedia >
/// progreso > sistema.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, uniffi::Enum,
)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    System,
    Progress,
    Media,
    Notification,
    Assistant,
    Call,
}

/// Interacción del usuario con la isla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserInput {
    HoverEnter,
    HoverLeave,
    Tap,
    LongPress,
    /// Gesto de descartar la tarjeta actual (no aplica a llamadas).
    Dismiss,
    /// Contraer sin descartar.
    Collapse,
    /// Pasar a la siguiente tarjeta activa (carrusel).
    Next,
    /// Volver a la tarjeta activa anterior (carrusel).
    Previous,
}

/// Elemento activo del scheduler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct DisplayItem {
    /// Id interno, con prefijo de categoría (p. ej. `media:Spotify`).
    pub id: String,
    /// Id de origen, el que usa `IslandEvent::Dismiss`.
    pub source_id: String,
    pub slot: Slot,
    pub priority: Priority,
    pub updated_ms: u64,
    pub expires_at_ms: Option<u64>,
    pub event: IslandEvent,
    /// Aspecto configurado del evento del sistema (color, icono…), si lo hay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<EventConfig>,
}

/// Pestaña de una tarjeta activa (una por fuente: Spotify, micrófono, VLC…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TabEntry {
    pub id: String,
    pub slot: Slot,
    /// Texto corto de la pestaña (nombre de la app o del sistema).
    pub label: String,
    pub selected: bool,
}

/// Estado que la UI debe pintar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct IslandSnapshot {
    pub mode: IslandMode,
    pub current: Option<DisplayItem>,
    /// Elementos activos que esperan detrás del actual.
    pub queued: u32,
    /// Una pestaña por tarjeta activa, en orden estable de llegada.
    pub tabs: Vec<TabEntry>,
    /// Próximo instante (ms) en que hay que llamar a `tick`, si lo hay.
    pub next_deadline_ms: Option<u64>,
}

/// Motor en Rust puro (lo usa el escritorio directamente).
#[derive(Debug, Clone)]
pub struct Engine {
    behavior: BehaviorConfig,
    items: Vec<DisplayItem>,
    mode: IslandMode,
    current_id: Option<String>,
    /// Tarjeta elegida a mano con las flechas; se suelta si llega contenido nuevo.
    pinned_id: Option<String>,
    mode_since_ms: u64,
    /// Eventos configurados; vacío = sin filtro (todo se muestra).
    events: Vec<EventConfig>,
}

impl Engine {
    pub fn new(behavior: BehaviorConfig) -> Self {
        Self {
            behavior,
            items: Vec::new(),
            mode: IslandMode::Idle,
            current_id: None,
            pinned_id: None,
            mode_since_ms: 0,
            events: Vec::new(),
        }
    }

    /// Fija los eventos configurados; se aplican a los eventos que lleguen a partir de ahora.
    pub fn set_events(&mut self, events: Vec<EventConfig>, now_ms: u64) -> IslandSnapshot {
        self.events = events;
        for item in &mut self.items {
            item.look = Self::look_for(&self.events, &item.event);
        }
        self.snapshot(now_ms)
    }

    pub fn set_behavior(&mut self, behavior: BehaviorConfig, now_ms: u64) -> IslandSnapshot {
        self.behavior = behavior;
        self.snapshot(now_ms)
    }

    pub fn mode(&self) -> IslandMode {
        self.mode
    }

    pub fn push_event(&mut self, event: IslandEvent, now_ms: u64) -> IslandSnapshot {
        self.ingest(event, now_ms);
        self.expire(now_ms);
        self.reconcile(now_ms);
        self.snapshot(now_ms)
    }

    pub fn input(&mut self, input: UserInput, now_ms: u64) -> IslandSnapshot {
        self.expire(now_ms);
        self.reconcile(now_ms);
        let has_item = self.current_id.is_some();
        match input {
            UserInput::HoverEnter if has_item && self.behavior.hover_expand => {
                self.set_mode(IslandMode::Expanded, now_ms)
            }
            UserInput::HoverLeave | UserInput::Collapse if self.mode == IslandMode::Expanded => {
                self.set_mode(IslandMode::Compact, now_ms)
            }
            UserInput::Tap if has_item => {
                let next = if self.mode == IslandMode::Expanded {
                    IslandMode::Compact
                } else {
                    IslandMode::Expanded
                };
                self.set_mode(next, now_ms)
            }
            UserInput::LongPress if has_item => self.set_mode(IslandMode::Expanded, now_ms),
            UserInput::Next | UserInput::Previous if self.items.len() > 1 => {
                // Mismo orden que las pestañas (orden de llegada).
                let order: Vec<String> = self.items.iter().map(|i| i.id.clone()).collect();
                let at = self
                    .current_id
                    .as_ref()
                    .and_then(|id| order.iter().position(|x| x == id))
                    .unwrap_or(0);
                let n = order.len();
                let to = if input == UserInput::Next {
                    (at + 1) % n
                } else {
                    (at + n - 1) % n
                };
                self.pinned_id = Some(order[to].clone());
                self.current_id = Some(order[to].clone());
                self.mode_since_ms = now_ms;
            }
            UserInput::Dismiss => {
                if let Some(id) = self.current_id.clone() {
                    let is_call = self.current().is_some_and(|item| item.slot == Slot::Call);
                    if !is_call {
                        self.items.retain(|item| item.id != id);
                        self.current_id = None;
                        self.mode = IslandMode::Idle;
                        self.reconcile(now_ms);
                    }
                }
            }
            _ => {}
        }
        self.snapshot(now_ms)
    }

    /// Elige la tarjeta de una pestaña. Se mantiene hasta que llegue contenido nuevo.
    pub fn select(&mut self, id: &str, now_ms: u64) -> IslandSnapshot {
        self.expire(now_ms);
        if self.items.iter().any(|item| item.id == id) {
            self.pinned_id = Some(id.to_owned());
            self.current_id = Some(id.to_owned());
            if self.mode == IslandMode::Idle || self.mode == IslandMode::Mini {
                self.set_mode(IslandMode::Compact, now_ms);
            }
        }
        self.reconcile(now_ms);
        self.snapshot(now_ms)
    }

    pub fn tick(&mut self, now_ms: u64) -> IslandSnapshot {
        self.expire(now_ms);
        self.reconcile(now_ms);
        if let Some(deadline) = self.settle_deadline() {
            if now_ms >= deadline {
                self.set_mode(IslandMode::Mini, now_ms);
            }
        }
        self.snapshot(now_ms)
    }

    pub fn snapshot(&self, _now_ms: u64) -> IslandSnapshot {
        let expiry = self
            .items
            .iter()
            .filter_map(|item| item.expires_at_ms)
            .min();
        let next_deadline_ms = match (expiry, self.settle_deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        IslandSnapshot {
            mode: self.mode,
            current: self.current().cloned(),
            queued: self.items.len().saturating_sub(1) as u32,
            tabs: self
                .items
                .iter()
                .map(|item| TabEntry {
                    id: item.id.clone(),
                    slot: item.slot,
                    label: tab_label(&item.event),
                    selected: self.current_id.as_deref() == Some(item.id.as_str()),
                })
                .collect(),
            next_deadline_ms,
        }
    }

    pub fn items(&self) -> &[DisplayItem] {
        &self.items
    }

    fn current(&self) -> Option<&DisplayItem> {
        let id = self.current_id.as_ref()?;
        self.items.iter().find(|item| &item.id == id)
    }

    fn set_mode(&mut self, mode: IslandMode, now_ms: u64) {
        if self.mode != mode {
            self.mode = mode;
            self.mode_since_ms = now_ms;
        }
    }

    fn settle_deadline(&self) -> Option<u64> {
        (self.mode == IslandMode::Compact && self.behavior.settle_ms > 0)
            .then(|| self.mode_since_ms.saturating_add(self.behavior.settle_ms))
    }

    /// Categoría efectiva para elegir tarjeta. Un aviso de sistema temporal
    /// (conectar auriculares, batería…) debe verse aunque suene música; al
    /// caducar, la multimedia vuelve a ocupar la isla.
    fn rank_slot(item: &DisplayItem) -> Slot {
        if item.slot == Slot::System && item.expires_at_ms.is_some() {
            Slot::Notification
        } else {
            item.slot
        }
    }

    fn best(&self) -> Option<&DisplayItem> {
        if let Some(pinned) = self
            .pinned_id
            .as_ref()
            .and_then(|id| self.items.iter().find(|i| &i.id == id))
        {
            return Some(pinned);
        }
        self.items
            .iter()
            .max_by_key(|item| (Self::rank_slot(item), item.priority, item.updated_ms))
    }

    fn reconcile(&mut self, now_ms: u64) {
        let best = self.best().map(|item| {
            let ringing = matches!(
                item.event,
                IslandEvent::Call {
                    state: CallState::Ringing,
                    ..
                }
            );
            (item.id.clone(), ringing)
        });
        match best {
            None => {
                self.current_id = None;
                self.set_mode(IslandMode::Idle, now_ms);
            }
            Some((best_id, ringing)) => {
                // Desplegada, la tarjeta que se está viendo no cambia sola (salvo una llamada entrante):
                // así un reproductor que pasa por pausa entre dos vídeos no cede el sitio a otro.
                let keep = self.mode == IslandMode::Expanded
                    && !ringing
                    && self
                        .current_id
                        .as_ref()
                        .is_some_and(|cur| self.items.iter().any(|item| &item.id == cur));
                let id = if keep {
                    self.current_id.clone().unwrap_or(best_id)
                } else {
                    best_id
                };
                let changed = self.current_id.as_deref() != Some(id.as_str());
                self.current_id = Some(id);
                if ringing {
                    self.set_mode(IslandMode::Expanded, now_ms);
                } else if changed && self.mode != IslandMode::Expanded {
                    // Contenido nuevo: se muestra compacto y reinicia la cuenta atrás.
                    self.mode = IslandMode::Compact;
                    self.mode_since_ms = now_ms;
                } else if self.mode == IslandMode::Idle {
                    self.set_mode(IslandMode::Compact, now_ms);
                }
            }
        }
    }

    fn expire(&mut self, now_ms: u64) {
        self.items
            .retain(|item| item.expires_at_ms.is_none_or(|t| t > now_ms));
    }

    fn look_for(events: &[EventConfig], event: &IslandEvent) -> Option<EventConfig> {
        match event {
            IslandEvent::System { kind, on, .. } => {
                system_event_config(events, *kind, *on).cloned()
            }
            _ => None,
        }
    }

    fn remove_where(&mut self, pred: impl Fn(&DisplayItem) -> bool) {
        self.items.retain(|item| !pred(item));
    }

    fn upsert(&mut self, item: DisplayItem) {
        match self
            .items
            .iter_mut()
            .find(|existing| existing.id == item.id)
        {
            Some(existing) => *existing = item,
            None => {
                // Contenido nuevo: deja de mandar la elección manual.
                self.pinned_id = None;
                self.items.push(item);
                // Las utilidades van siempre al final de las pestañas y Ajustes es la más a la izquierda de ellas.
                self.items.sort_by_key(|item| match item.id.as_str() {
                    "settings" => 1,
                    "controls" | "launcher" | "clipboard" => 2,
                    _ => 0,
                });
            }
        }
    }

    fn ingest(&mut self, event: IslandEvent, now_ms: u64) {
        let b = &self.behavior;
        let after = |ms: u64| Some(now_ms.saturating_add(ms));
        let (id, source_id, slot, priority, expires_at_ms) = match &event {
            IslandEvent::Media { app, playing, .. } => (
                format!("media:{app}"),
                app.clone(),
                // En pausa sigue disponible, pero cede ante casi todo.
                if *playing { Slot::Media } else { Slot::System },
                Priority::Normal,
                None,
            ),
            IslandEvent::Notification { id, .. } => (
                format!("notification:{id}"),
                id.clone(),
                Slot::Notification,
                Priority::Normal,
                after(b.notification_ms),
            ),
            IslandEvent::Progress { id, done, .. } => (
                format!("progress:{id}"),
                id.clone(),
                Slot::Progress,
                Priority::Normal,
                if *done {
                    after(b.progress_done_ms)
                } else {
                    None
                },
            ),
            IslandEvent::Call { id, state, .. } => {
                let key = format!("call:{id}");
                if *state == CallState::Ended {
                    self.remove_where(|item| item.id == key);
                    return;
                }
                (key, id.clone(), Slot::Call, Priority::Critical, None)
            }
            IslandEvent::System {
                kind, on, value, ..
            } => {
                let name = serde_json::to_value(kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let key = format!("system:{name}");
                if !system_event_allowed(&self.events, *kind, *on, *value) {
                    self.remove_where(|item| item.id == key);
                    return;
                }
                // Micrófono y cámara siguen en uso hasta que se liberan: su pestaña
                // no caduca y desaparece cuando dejan de usarse.
                let sticky = matches!(kind, SystemKind::Microphone | SystemKind::Camera);
                if sticky && !*on {
                    self.remove_where(|item| item.id == key);
                    return;
                }
                (
                    key,
                    name,
                    Slot::System,
                    Priority::Low,
                    if sticky { None } else { after(b.system_ms) },
                )
            }
            IslandEvent::Provider { card } => {
                let slot = match card.priority {
                    Priority::Critical => Slot::Assistant,
                    Priority::High => Slot::Media,
                    Priority::Normal => Slot::Progress,
                    Priority::Low => Slot::System,
                };
                (
                    card.id.clone(),
                    card.id.clone(),
                    slot,
                    card.priority,
                    card.expires_at_ms,
                )
            }
            IslandEvent::Dismiss { id } => {
                let id = id.clone();
                self.remove_where(|item| item.id == id || item.source_id == id);
                return;
            }
        };
        let look = Self::look_for(&self.events, &event);
        self.upsert(DisplayItem {
            id,
            source_id,
            slot,
            priority,
            updated_ms: now_ms,
            expires_at_ms,
            event,
            look,
        });
    }
}

fn system_name(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::Battery => "Batería",
        SystemKind::Charging => "Carga",
        SystemKind::Bluetooth => "Bluetooth",
        SystemKind::Usb => "USB",
        SystemKind::Wifi => "Wi-Fi",
        SystemKind::Location => "Ubicación",
        SystemKind::PowerSaver => "Ahorro",
        SystemKind::Unlock => "Desbloqueo",
        SystemKind::Microphone => "Micro",
        SystemKind::Camera => "Cámara",
        SystemKind::Hotspot => "Punto de acceso",
        SystemKind::Vpn => "VPN",
        SystemKind::Headphones => "Auriculares",
        SystemKind::SoundMode => "Sonido",
        SystemKind::Dnd => "No molestar",
        SystemKind::AdaptiveBrightness => "Brillo",
        SystemKind::DarkTheme => "Tema",
        SystemKind::AutoRotate => "Giro",
    }
}

fn tab_label(event: &IslandEvent) -> String {
    match event {
        IslandEvent::Media { app, .. } | IslandEvent::Notification { app, .. } => app.clone(),
        IslandEvent::Progress { label, .. } => label.clone(),
        IslandEvent::Call { caller, .. } => caller.clone(),
        IslandEvent::System { kind, .. } => system_name(*kind).to_owned(),
        IslandEvent::Provider { card } => card.provider.clone(),
        IslandEvent::Dismiss { .. } => String::new(),
    }
}

/// Envoltorio con estado compartido para Kotlin/Swift.
#[derive(uniffi::Object)]
pub struct IslandEngine {
    inner: Mutex<Engine>,
}

impl IslandEngine {
    fn with<T>(&self, f: impl FnOnce(&mut Engine) -> T) -> T {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

#[uniffi::export]
impl IslandEngine {
    #[uniffi::constructor]
    pub fn new(behavior: BehaviorConfig) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Engine::new(behavior)),
        })
    }

    pub fn push_event(&self, event: IslandEvent, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.push_event(event, now_ms))
    }

    pub fn input(&self, input: UserInput, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.input(input, now_ms))
    }

    pub fn select(&self, id: String, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.select(&id, now_ms))
    }

    pub fn tick(&self, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.tick(now_ms))
    }

    pub fn snapshot(&self, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.snapshot(now_ms))
    }

    pub fn set_behavior(&self, behavior: BehaviorConfig, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.set_behavior(behavior, now_ms))
    }

    pub fn set_events(&self, events: Vec<EventConfig>, now_ms: u64) -> IslandSnapshot {
        self.with(|e| e.set_events(events, now_ms))
    }
}

#[cfg(test)]
mod sticky_tests {
    use super::*;

    fn media(app: &str, playing: bool) -> IslandEvent {
        IslandEvent::Media {
            app: app.into(),
            title: "t".into(),
            artist: None,
            playing,
            position_ms: 0,
            duration_ms: 0,
        }
    }

    #[test]
    fn expanded_card_stays_when_its_player_pauses() {
        let mut engine = Engine::new(BehaviorConfig::default());
        engine.push_event(media("spotify", true), 1);
        engine.push_event(media("youtube", true), 2);
        engine.select("media:youtube", 3);
        engine.input(UserInput::Tap, 4);
        assert_eq!(engine.snapshot(5).mode, IslandMode::Expanded);
        // YouTube pasa por pausa entre dos vídeos mientras Spotify sigue sonando.
        let snap = engine.push_event(media("youtube", false), 6);
        assert_eq!(snap.current.unwrap().id, "media:youtube");
        assert_eq!(snap.mode, IslandMode::Expanded);
    }
}
