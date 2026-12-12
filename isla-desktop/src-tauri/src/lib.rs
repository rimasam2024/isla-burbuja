#[cfg(any(windows, target_os = "macos"))]
#[allow(dead_code)]
mod clipboard;
#[allow(dead_code)]
mod launcher;
mod platform;

use isla_core::{
    CallState, Engine, IslandConfig, IslandEvent, IslandSnapshot, UserInput, color_roles,
    config_default, config_from_json, config_to_json, css_theme, motion_tokens,
};
use serde::Serialize;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, Weak},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager, WebviewWindow};

struct AppState {
    engine: Mutex<Engine>,
    config: Mutex<IslandConfig>,
    config_path: PathBuf,
    app: tauri::AppHandle,
    timer: Arc<TimerControl>,
}

struct TimerControl {
    deadline_ms: Mutex<Option<u64>>,
    changed: Condvar,
}

impl TimerControl {
    fn new() -> Self {
        Self {
            deadline_ms: Mutex::new(None),
            changed: Condvar::new(),
        }
    }

    fn schedule(&self, deadline_ms: Option<u64>) {
        if let Ok(mut deadline) = self.deadline_ms.lock() {
            *deadline = deadline_ms;
            self.changed.notify_one();
        }
    }
}

#[derive(Serialize)]
struct MonitorInfo {
    name: String,
    width: u32,
    height: u32,
    scale: f64,
    primary: bool,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn emit_snapshot(app: &tauri::AppHandle, snapshot: &IslandSnapshot) {
    let _ = app.emit("island://snapshot", snapshot);
}

fn arm_timer(state: &Arc<AppState>, snapshot: &IslandSnapshot) {
    // Se relee el plazo del motor: si dos operaciones terminan fuera de orden,
    // una instantánea vieja no debe pisar el plazo más reciente.
    let deadline = state
        .engine
        .lock()
        .map(|engine| engine.snapshot(now_ms()).next_deadline_ms)
        .unwrap_or(snapshot.next_deadline_ms);
    state.timer.schedule(deadline);
}

fn start_timer(state: &Arc<AppState>) {
    let timer = Arc::clone(&state.timer);
    let state = Arc::downgrade(state);
    std::thread::spawn(move || timer_worker(timer, state));
}

fn timer_worker(timer: Arc<TimerControl>, state: Weak<AppState>) {
    let Ok(mut deadline) = timer.deadline_ms.lock() else {
        return;
    };
    loop {
        let Some(target) = *deadline else {
            let Ok(next) = timer.changed.wait(deadline) else {
                return;
            };
            deadline = next;
            continue;
        };
        let wait_ms = target.saturating_sub(now_ms());
        if wait_ms > 0 {
            let Ok((next, timeout)) = timer
                .changed
                .wait_timeout(deadline, std::time::Duration::from_millis(wait_ms))
            else {
                return;
            };
            deadline = next;
            if !timeout.timed_out() {
                continue;
            }
            if *deadline != Some(target) {
                continue;
            }
        }
        *deadline = None;
        drop(deadline);
        if let Some(state) = state.upgrade() {
            if let Ok(snapshot) = state.engine.lock().map(|mut engine| engine.tick(now_ms())) {
                emit_snapshot(&state.app, &snapshot);
                arm_timer(&state, &snapshot);
            }
        } else {
            return;
        }
        let Ok(next) = timer.deadline_ms.lock() else {
            return;
        };
        deadline = next;
    }
}

/// Punto único por el que las fuentes nativas (multimedia, sistema, descargas…)
/// entregan eventos al motor. Es seguro llamarlo desde cualquier hilo.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn ingest(app: &tauri::AppHandle, event: IslandEvent) {
    let Some(state) = app.try_state::<Arc<AppState>>() else {
        return;
    };
    let state = Arc::clone(state.inner());
    let snapshot = match state.engine.lock() {
        Ok(mut engine) => engine.push_event(event, now_ms()),
        Err(_) => return,
    };
    publish(&state, snapshot);
}

fn publish(state: &Arc<AppState>, snapshot: IslandSnapshot) -> IslandSnapshot {
    emit_snapshot(&state.app, &snapshot);
    arm_timer(state, &snapshot);
    snapshot
}

#[tauri::command]
fn get_snapshot(state: tauri::State<'_, Arc<AppState>>) -> Result<IslandSnapshot, String> {
    state
        .engine
        .lock()
        .map_err(|e| e.to_string())
        .map(|e| e.snapshot(now_ms()))
}

#[tauri::command]
fn island_input(
    input: UserInput,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandSnapshot, String> {
    let snapshot = state
        .engine
        .lock()
        .map_err(|e| e.to_string())?
        .input(input, now_ms());
    Ok(publish(state.inner(), snapshot))
}

#[tauri::command]
fn push_demo_event(
    kind: String,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandSnapshot, String> {
    if kind == "dismiss_all" {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        let ids: Vec<String> = engine
            .items()
            .iter()
            .map(|item| item.source_id.clone())
            .collect();
        let mut snapshot = engine.snapshot(now_ms());
        for id in ids {
            snapshot = engine.push_event(IslandEvent::Dismiss { id }, now_ms());
        }
        drop(engine);
        return Ok(publish(state.inner(), snapshot));
    }
    let event = match kind.as_str() {
        "media" => IslandEvent::Media {
            app: "Reproductor de música".into(),
            title: "Midnight City".into(),
            artist: Some("M83".into()),
            playing: true,
            position_ms: 42_000,
            duration_ms: 244_000,
        },
        "notification" => IslandEvent::Notification {
            id: "demo-notification".into(),
            app: "Mensajes".into(),
            title: "Nuevo mensaje".into(),
            body: "Tienes una notificación nueva".into(),
            can_reply: false,
        },
        "call" => IslandEvent::Call {
            id: "demo-call".into(),
            caller: "Llamada de prueba".into(),
            state: CallState::Ringing,
        },
        "progress" => IslandEvent::Progress {
            id: "demo-progress".into(),
            label: "Descarga de prueba".into(),
            fraction: 0.62,
            done: false,
        },
        _ => return Err("Tipo de evento desconocido".into()),
    };
    let snapshot = state
        .engine
        .lock()
        .map_err(|e| e.to_string())?
        .push_event(event, now_ms());
    Ok(publish(state.inner(), snapshot))
}

/// Elige la tarjeta de una pestaña (Spotify, micrófono, VLC…).
#[tauri::command]
fn island_select(
    id: String,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandSnapshot, String> {
    let snapshot = state
        .engine
        .lock()
        .map_err(|e| e.to_string())?
        .select(&id, now_ms());
    Ok(publish(state.inner(), snapshot))
}

/// Carátulas ya leídas (la interfaz puede haberse cargado después del evento).
#[tauri::command]
fn get_artworks() -> std::collections::HashMap<String, Option<String>> {
    #[cfg(windows)]
    return platform::windows::media::artworks();
    #[cfg(not(windows))]
    std::collections::HashMap::new()
}

/// Controles de transporte multimedia (`play_pause`, `next`, `previous`, `seek`).
#[tauri::command]
fn media_control(
    action: String,
    position_ms: Option<u64>,
    app: Option<String>,
) -> Result<(), String> {
    #[cfg(windows)]
    return platform::windows::media::control(&action, position_ms, app.as_deref());
    #[cfg(not(windows))]
    {
        let _ = (action, position_ms, app);
        Err("Multimedia no disponible en esta plataforma todavía".into())
    }
}

/// Niveles actuales de los sliders (0.0..=1.0); `None` si el SO no los expone.
#[derive(Serialize)]
struct Levels {
    volume: Option<f32>,
    brightness: Option<f32>,
}

#[tauri::command]
fn get_levels() -> Levels {
    #[cfg(windows)]
    return Levels {
        volume: platform::windows::volume::get(),
        brightness: platform::windows::brightness::get(),
    };
    #[cfg(not(windows))]
    Levels {
        volume: None,
        brightness: None,
    }
}

/// Ajusta un slider (`volume` o `brightness`) con un valor entre 0 y 1.
#[tauri::command]
fn set_level(kind: String, value: f32) -> Result<(), String> {
    #[cfg(windows)]
    return match kind.as_str() {
        "volume" => platform::windows::volume::set(value),
        "brightness" => platform::windows::brightness::set(value),
        _ => Err("Control desconocido".into()),
    };
    #[cfg(not(windows))]
    {
        let _ = (kind, value);
        Err("Controles no disponibles en esta plataforma todavía".into())
    }
}

/// Aplicaciones con audio y su volumen individual.
#[cfg(windows)]
#[tauri::command]
fn get_app_volumes() -> Vec<platform::windows::volume::AppVolume> {
    platform::windows::volume::list_apps()
}

#[cfg(not(windows))]
#[tauri::command]
fn get_app_volumes() -> Vec<String> {
    Vec::new()
}

/// Ajusta el volumen (0 a 1) de una aplicación por nombre de proceso.
#[tauri::command]
fn set_app_volume(name: String, value: f32) -> Result<(), String> {
    #[cfg(windows)]
    return platform::windows::volume::set_app(&name, value);
    #[cfg(not(windows))]
    {
        let _ = (name, value);
        Err("Volumen por aplicación no disponible en esta plataforma todavía".into())
    }
}

/// Muestra la tarjeta de controles (volumen y brillo) en la isla.
pub(crate) fn show_controls(app: &tauri::AppHandle) {
    use isla_core::{Card, Priority};
    ingest(
        app,
        IslandEvent::Provider {
            card: Card {
                id: "controls".into(),
                provider: "controls".into(),
                priority: Priority::High,
                title: "Controles".into(),
                subtitle: None,
                icon: None,
                progress: None,
                actions: vec![],
                expires_at_ms: None,
            },
        },
    );
}

#[tauri::command]
fn get_config(state: tauri::State<'_, Arc<AppState>>) -> Result<IslandConfig, String> {
    state
        .config
        .lock()
        .map_err(|e| e.to_string())
        .map(|c| c.clone())
}

#[tauri::command]
fn set_config(
    config: IslandConfig,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandConfig, String> {
    let json = config_to_json(config).map_err(|e| e.to_string())?;
    let validated = config_from_json(json.clone()).map_err(|e| e.to_string())?;
    if let Some(parent) = state.config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&state.config_path, json).map_err(|e| e.to_string())?;
    *state.config.lock().map_err(|e| e.to_string())? = validated.clone();
    let snapshot = state
        .engine
        .lock()
        .map_err(|e| e.to_string())?
        .set_behavior(validated.behavior.clone(), now_ms());
    publish(state.inner(), snapshot);
    if let Some(window) = state.app.get_webview_window("island") {
        let _ = place_window(&window, &validated);
    }
    #[cfg(windows)]
    if let Some(window) = state.app.get_webview_window("island") {
        platform::windows::hover::update_rect(&window);
    }
    emit_theme(&state.app, &validated);
    Ok(validated)
}

#[tauri::command]
fn list_monitors(window: WebviewWindow) -> Result<Vec<MonitorInfo>, String> {
    let primary = window.primary_monitor().map_err(|e| e.to_string())?;
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    Ok(monitors
        .into_iter()
        .map(|m| MonitorInfo {
            name: m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("{}x{}", m.size().width, m.size().height)),
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
            primary: primary
                .as_ref()
                .is_some_and(|p| p.name() == m.name() && p.position() == m.position()),
        })
        .collect())
}

fn emit_theme(app: &tauri::AppHandle, config: &IslandConfig) {
    let theme = &config.theme;
    let dark = match theme.mode {
        isla_core::ThemeMode::Dark => true,
        isla_core::ThemeMode::Light => false,
        isla_core::ThemeMode::System => system_dark(),
    };
    let seed = if theme.color_source == isla_core::ColorSource::Custom {
        theme.custom_seed_argb
    } else {
        system_accent().unwrap_or(theme.custom_seed_argb)
    };
    let roles = color_roles(seed, dark, theme.variant, theme.contrast);
    let css = css_theme(roles, motion_tokens(theme.motion), dark);
    let _ = app.emit("island://theme", css);
}

#[tauri::command]
fn get_theme(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?;
    let theme = &config.theme;
    let dark = match theme.mode {
        isla_core::ThemeMode::Dark => true,
        isla_core::ThemeMode::Light => false,
        isla_core::ThemeMode::System => system_dark(),
    };
    let seed = if theme.color_source == isla_core::ColorSource::Custom {
        theme.custom_seed_argb
    } else {
        system_accent().unwrap_or(theme.custom_seed_argb)
    };
    Ok(css_theme(
        color_roles(seed, dark, theme.variant, theme.contrast),
        motion_tokens(theme.motion),
        dark,
    ))
}

#[cfg(windows)]
fn system_accent() -> Option<u32> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let settings = UISettings::new().ok()?;
    let color = settings.GetColorValue(UIColorType::Accent).ok()?;
    Some(u32::from_be_bytes([color.A, color.R, color.G, color.B]))
}
#[cfg(not(windows))]
fn system_accent() -> Option<u32> {
    // TODO: integrar la preferencia de acento del sistema en esta plataforma.
    None
}
#[cfg(windows)]
fn system_dark() -> bool {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let Ok(settings) = UISettings::new() else {
        return false;
    };
    let Ok(color) = settings.GetColorValue(UIColorType::Background) else {
        return false;
    };
    (u32::from(color.R) * 299 + u32::from(color.G) * 587 + u32::from(color.B) * 114) / 1000 < 128
}

#[cfg(windows)]
fn start_theme_listener(app: tauri::AppHandle) {
    use windows::{
        Foundation::TypedEventHandler,
        UI::ViewManagement::UISettings,
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    };
    std::thread::spawn(move || {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        let Ok(settings) = UISettings::new() else {
            return;
        };
        let callback_app = app.clone();
        let handler = TypedEventHandler::new(move |_, _| {
            let app = callback_app.clone();
            let emitter = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(state) = emitter.try_state::<Arc<AppState>>()
                    && let Ok(config) = state.config.lock()
                {
                    emit_theme(&emitter, &config);
                }
            });
            Ok(())
        });
        let Ok(_token) = settings.ColorValuesChanged(&handler) else {
            return;
        };
        loop {
            std::thread::park();
        }
    });
}
#[cfg(not(windows))]
fn start_theme_listener(_app: tauri::AppHandle) {}

#[cfg(not(windows))]
fn system_dark() -> bool {
    false
}

fn place_window(window: &WebviewWindow, config: &IslandConfig) -> tauri::Result<()> {
    let monitors = window.available_monitors()?;
    let primary = window.primary_monitor()?;
    let monitor = if config.desktop.monitor == isla_core::MonitorChoice::Named {
        monitors
            .iter()
            .find(|m| {
                m.name()
                    .is_some_and(|name| name == &config.desktop.monitor_name)
            })
            .cloned()
            .or(primary)
    } else {
        primary
    };
    let Some(monitor) = monitor else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let size = window.outer_size()?;
    let width = f64::from(size.width) / window.scale_factor()?;
    let x = f64::from(monitor.position().x) / scale
        + (f64::from(monitor.size().width) / scale - width) / 2.0
        + config.desktop.offset_x;
    let y = f64::from(monitor.position().y) / scale + config.desktop.offset_y;
    window.set_position(tauri::LogicalPosition::new(x, y))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts(["ctrl+alt+i"])
                .expect("atajo no válido")
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        show_controls(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let config_path = config_dir.join("config.json");
            let config = fs::read_to_string(&config_path)
                .ok()
                .and_then(|json| config_from_json(json).ok())
                .unwrap_or_else(config_default);
            let state = Arc::new(AppState {
                engine: Mutex::new(Engine::new(config.behavior.clone())),
                config: Mutex::new(config.clone()),
                config_path,
                app: app.handle().clone(),
                timer: Arc::new(TimerControl::new()),
            });
            app.manage(Arc::clone(&state));
            start_timer(&state);
            start_theme_listener(app.handle().clone());
            let window = app.get_webview_window("island").expect("island window");
            place_window(&window, &config)?;
            window.set_ignore_cursor_events(true)?;
            #[cfg(windows)]
            {
                platform::windows::hover::start(app.handle().clone(), window.clone());
                platform::windows::media::start(app.handle().clone());
                platform::windows::battery::start(app.handle().clone());
                platform::windows::privacy::start(app.handle().clone());
                platform::windows::devices::start(app.handle().clone());
                platform::windows::downloads::start(app.handle().clone());
                platform::windows::notifications::start(app.handle().clone());
            }
            #[cfg(target_os = "macos")]
            platform::macos::start(app.handle().clone());
            emit_theme(app.handle(), &config);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            island_input,
            island_select,
            push_demo_event,
            get_snapshot,
            media_control,
            get_artworks,
            get_config,
            set_config,
            get_theme,
            list_monitors,
            get_levels,
            set_level,
            get_app_volumes,
            set_app_volume
        ])
        .build(tauri::generate_context!())
        .expect("error al iniciar la aplicación")
        .run(|app, event| {
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::ScaleFactorChanged { .. },
                ..
            } = event
                && label == "island"
                && let Some(state) = app.try_state::<Arc<AppState>>()
                && let Ok(config) = state.config.lock()
                && let Some(window) = app.get_webview_window("island")
            {
                let _ = place_window(&window, &config);
                #[cfg(windows)]
                platform::windows::hover::update_rect(&window);
            }
        });
}

#[cfg(test)]
mod timer_tests {
    use super::TimerControl;

    #[test]
    fn timer_deadline_can_be_reprogrammed_and_cancelled() {
        let timer = TimerControl::new();
        timer.schedule(Some(10_000));
        timer.schedule(Some(20_000));
        assert_eq!(*timer.deadline_ms.lock().unwrap(), Some(20_000));
        timer.schedule(None);
        assert_eq!(*timer.deadline_ms.lock().unwrap(), None);
    }
}
