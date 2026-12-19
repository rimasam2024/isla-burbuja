#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod clipboard;
mod comidas;
mod launcher;
mod platform;

use isla_core::{
    CallState, Engine, EventKind, IslandConfig, IslandEvent, IslandSnapshot, UserInput,
    color_roles, config_default, config_from_json, config_to_json, css_theme, event_sample,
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

/// Datos de las utilidades: lanzador y historial del portapapeles.
struct Tools {
    clip: Mutex<clipboard::ClipboardHistory>,
    clip_path: PathBuf,
    launcher_path: PathBuf,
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

/// Vista previa del editor de eventos: dispara el evento por el camino real, con su aspecto y su animación.
#[tauri::command]
fn preview_event(
    kind: EventKind,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandSnapshot, String> {
    let threshold = state
        .config
        .lock()
        .map_err(|e| e.to_string())?
        .events
        .iter()
        .find(|e| e.kind == kind)
        .and_then(|e| e.threshold_percent);
    let event = event_sample(kind, threshold).ok_or("Este evento aún no tiene vista previa")?;
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        if engine.items().iter().any(|i| i.event == event) {
            // Mismo evento todavía visible: se retira para que la entrada se repita.
            let id = engine
                .items()
                .iter()
                .find(|i| i.event == event)
                .map(|i| i.source_id.clone());
            if let Some(id) = id {
                engine.push_event(IslandEvent::Dismiss { id }, now_ms());
            }
        }
        engine.push_event(event, now_ms())
    };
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
    #[cfg(target_os = "linux")]
    return platform::linux::media::control(&action, position_ms, app.as_deref());
    #[cfg(not(any(windows, target_os = "linux")))]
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
    #[cfg(target_os = "macos")]
    return Levels {
        volume: platform::macos::controls::volume(),
        brightness: platform::macos::controls::brightness(),
    };
    #[cfg(target_os = "linux")]
    return Levels {
        volume: platform::linux::controls::volume(),
        brightness: platform::linux::controls::brightness(),
    };
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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
    #[cfg(target_os = "macos")]
    return match kind.as_str() {
        "volume" => platform::macos::controls::set_volume(value),
        "brightness" => platform::macos::controls::set_brightness(value),
        _ => Err("Control desconocido".into()),
    };
    #[cfg(target_os = "linux")]
    return match kind.as_str() {
        "volume" => platform::linux::controls::set_volume(value),
        "brightness" => platform::linux::controls::set_brightness(value),
        _ => Err("Control desconocido".into()),
    };
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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

#[cfg(target_os = "linux")]
#[tauri::command]
fn get_app_volumes() -> Vec<platform::linux::controls::AppVolume> {
    platform::linux::controls::app_volumes()
}

#[cfg(not(any(windows, target_os = "linux")))]
#[tauri::command]
fn get_app_volumes() -> Vec<String> {
    Vec::new()
}

/// Ajusta el volumen (0 a 1) de una aplicación por nombre de proceso.
#[tauri::command]
fn set_app_volume(name: String, value: f32) -> Result<(), String> {
    #[cfg(windows)]
    return platform::windows::volume::set_app(&name, value);
    #[cfg(target_os = "linux")]
    return platform::linux::controls::set_app_volume(&name, value);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (name, value);
        Err("Volumen por aplicación no disponible en esta plataforma todavía".into())
    }
}

/// Muestra una tarjeta de utilidad (`controls`, `launcher` o `clipboard`) en la isla.
pub(crate) fn show_panel(app: &tauri::AppHandle, id: &str, title: &str) {
    use isla_core::{Card, Priority};
    ingest(
        app,
        IslandEvent::Provider {
            card: Card {
                id: id.into(),
                provider: id.into(),
                priority: Priority::High,
                title: title.into(),
                subtitle: None,
                icon: None,
                progress: None,
                actions: vec![],
                expires_at_ms: None,
            },
        },
    );
    if id != "controls"
        && let Some(window) = app.get_webview_window("island")
    {
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.set_focus();
    }
}

/// Abre un panel de la isla (p. ej. `comidas_setup`) desde la interfaz.
#[tauri::command]
fn open_panel(app: tauri::AppHandle, id: String, title: String) {
    show_panel(&app, &id, &title);
}

/// Abre el selector de archivos del sistema para elegir un programa o script.
#[tauri::command]
async fn pick_launch_file(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .add_filter(
            "Programas y scripts",
            &["exe", "lnk", "bat", "cmd", "ps1", "py", "sh"],
        )
        .add_filter("Todos los archivos", &["*"])
        .blocking_pick_file()
        .and_then(|path| path.into_path().ok())
        .map(|path| path.to_string_lossy().into_owned())
}

fn tools(state: &tauri::State<'_, Arc<Tools>>) -> Arc<Tools> {
    Arc::clone(state)
}

#[tauri::command]
fn launcher_list(query: String, state: tauri::State<'_, Arc<Tools>>) -> Vec<launcher::LaunchEntry> {
    launcher::search(&launcher::load(&tools(&state).launcher_path), &query)
}

#[tauri::command]
fn launcher_add(
    name: String,
    target: String,
    state: tauri::State<'_, Arc<Tools>>,
) -> Result<(), String> {
    let target = target.trim().trim_matches('"').to_string();
    let name = name.trim().to_string();
    if name.is_empty() || target.is_empty() {
        return Err("Indica un nombre y una ruta".into());
    }
    let kind = match std::path::Path::new(&target)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("ps1" | "bat" | "cmd" | "sh" | "py") => launcher::LaunchKind::Script,
        _ => launcher::LaunchKind::Program,
    };
    let tools = tools(&state);
    let mut entries = launcher::load(&tools.launcher_path);
    entries.push(launcher::LaunchEntry {
        id: now_ms().to_string(),
        name,
        target,
        args: vec![],
        kind,
    });
    launcher::save(&tools.launcher_path, &entries).map_err(|e| e.to_string())
}

#[tauri::command]
fn launcher_remove(id: String, state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    let tools = tools(&state);
    let mut entries = launcher::load(&tools.launcher_path);
    entries.retain(|e| e.id != id);
    launcher::save(&tools.launcher_path, &entries).map_err(|e| e.to_string())
}

#[tauri::command]
fn launcher_launch(id: String, state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    let entries = launcher::load(&tools(&state).launcher_path);
    let entry = entries
        .iter()
        .find(|e| e.id == id)
        .ok_or("La entrada ya no existe")?;
    launcher::launch(entry)
}

#[tauri::command]
fn clipboard_list(query: String, state: tauri::State<'_, Arc<Tools>>) -> Vec<clipboard::ClipEntry> {
    let tools = tools(&state);
    let Ok(history) = tools.clip.lock() else {
        return Vec::new();
    };
    if query.trim().is_empty() {
        history.entries().to_vec()
    } else {
        history.search(&query)
    }
}

/// Aplica un cambio al historial y lo guarda.
fn edit_clipboard(
    state: &tauri::State<'_, Arc<Tools>>,
    change: impl FnOnce(&mut clipboard::ClipboardHistory),
) -> Result<(), String> {
    let tools = tools(state);
    let mut history = tools.clip.lock().map_err(|e| e.to_string())?;
    change(&mut history);
    clipboard::save(&history, &tools.clip_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn clipboard_pin(id: u64, state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    edit_clipboard(&state, |h| h.toggle_pin(id))
}

#[tauri::command]
fn clipboard_remove(id: u64, state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    edit_clipboard(&state, |h| h.remove(id))
}

#[tauri::command]
fn clipboard_clear(state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    edit_clipboard(&state, |h| h.clear_unpinned())
}

/// Copia una entrada del historial al portapapeles del sistema.
#[tauri::command]
fn clipboard_copy(id: u64, state: tauri::State<'_, Arc<Tools>>) -> Result<(), String> {
    let text = {
        let tools = tools(&state);
        let history = tools.clip.lock().map_err(|e| e.to_string())?;
        history
            .entries()
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.text.clone())
            .ok_or("La entrada ya no existe")?
    };
    #[cfg(windows)]
    return clipboard::write_text(&text);
    #[cfg(not(windows))]
    {
        let _ = text;
        Err("Portapapeles no disponible en esta plataforma todavía".into())
    }
}

#[tauri::command]
fn get_config(state: tauri::State<'_, Arc<AppState>>) -> Result<IslandConfig, String> {
    state
        .config
        .lock()
        .map_err(|e| e.to_string())
        .map(|c| c.clone())
}

/// Registra los atajos globales de la configuración, sustituyendo los anteriores.
fn register_shortcuts(
    app: &tauri::AppHandle,
    shortcuts: &isla_core::ShortcutsConfig,
) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let manager = app.global_shortcut();
    manager.unregister_all().map_err(|e| e.to_string())?;
    let mut errors: Vec<String> = Vec::new();
    for shortcut in [
        &shortcuts.controls,
        &shortcuts.launcher,
        &shortcuts.clipboard,
        &shortcuts.settings,
        &shortcuts.clock,
    ] {
        // Se intentan todos: que uno esté ocupado por otra aplicación no debe dejar sin registrar los demás.
        if let Err(e) = manager.register(shortcut.as_str()) {
            errors.push(format!("No se pudo registrar «{shortcut}»: {e}"));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

#[tauri::command]
fn set_config(
    config: IslandConfig,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<IslandConfig, String> {
    apply_config(config, state.inner())
}

/// Valida, guarda y aplica una configuración (también la importada de un archivo).
fn apply_config(config: IslandConfig, state: &Arc<AppState>) -> Result<IslandConfig, String> {
    let json = config_to_json(config).map_err(|e| e.to_string())?;
    let validated = config_from_json(json.clone()).map_err(|e| e.to_string())?;
    let previous = state.config.lock().map_err(|e| e.to_string())?.clone();
    if previous.desktop.shortcuts != validated.desktop.shortcuts
        && let Err(error) = register_shortcuts(&state.app, &validated.desktop.shortcuts)
    {
        let _ = register_shortcuts(&state.app, &previous.desktop.shortcuts);
        return Err(error);
    }
    if let Some(parent) = state.config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&state.config_path, json).map_err(|e| e.to_string())?;
    *state.config.lock().map_err(|e| e.to_string())? = validated.clone();
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.set_events(validated.events.clone(), now_ms());
        engine.set_behavior(validated.behavior.clone(), now_ms())
    };
    publish(state, snapshot);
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

/// Guarda la configuración actual en un archivo JSON elegido por el usuario.
#[tauri::command]
async fn export_config(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let config = state.config.lock().map_err(|e| e.to_string())?.clone();
    let json = config_to_json(config).map_err(|e| e.to_string())?;
    let Some(path) = app
        .dialog()
        .file()
        .set_file_name("isla-burbuja-config.json")
        .add_filter("Configuración (JSON)", &["json"])
        .blocking_save_file()
        .and_then(|path| path.into_path().ok())
    else {
        return Ok(false);
    };
    fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Importa una configuración JSON (también la exportada desde Android) y la aplica.
#[tauri::command]
async fn import_config(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<Option<IslandConfig>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Configuración (JSON)", &["json"])
        .blocking_pick_file()
        .and_then(|path| path.into_path().ok())
    else {
        return Ok(None);
    };
    let json = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let config = config_from_json(json).map_err(|e| e.to_string())?;
    apply_config(config, state.inner()).map(Some)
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

/// Hoja CSS completa: colores, resortes con la animación aplicada y apariencia.
fn theme_css(app: &tauri::AppHandle, config: &IslandConfig) -> String {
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
    let appearance = app
        .get_webview_window("island")
        .and_then(|window| {
            target_monitor(&window, config)
                .ok()
                .flatten()
                .map(|monitor| {
                    isla_core::effective_appearance(config, &monitor_profile_key(&monitor))
                })
        })
        .unwrap_or_else(|| config.appearance.clone());
    let roles = color_roles(seed, dark, theme.variant, theme.contrast);
    let motion = isla_core::animated_motion(theme.motion, config.animation.clone());
    let mut css = css_theme(roles, motion, dark);
    css.push('\n');
    css.push_str(&isla_core::css_look(
        appearance,
        config.animation.clone(),
        dark,
    ));
    css
}

fn emit_theme(app: &tauri::AppHandle, config: &IslandConfig) {
    let _ = app.emit("island://theme", theme_css(app, config));
}

#[tauri::command]
fn get_theme(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?.clone();
    Ok(theme_css(&state.app, &config))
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

/// Monitor donde va la isla según la configuración (el principal si no se encuentra).
fn target_monitor(
    window: &WebviewWindow,
    config: &IslandConfig,
) -> tauri::Result<Option<tauri::Monitor>> {
    // Wayland no tiene monitor principal (`primary_monitor` devuelve `None`): se usa el primero.
    let primary = match window.primary_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.available_monitors()?.into_iter().next(),
    };
    if config.desktop.monitor != isla_core::MonitorChoice::Named {
        return Ok(primary);
    }
    Ok(window
        .available_monitors()?
        .into_iter()
        .find(|m| {
            m.name()
                .is_some_and(|name| name == &config.desktop.monitor_name)
        })
        .or(primary))
}

/// Clave de perfil de un monitor: nombre, resolución en píxeles, orientación y escala.
fn monitor_profile_key(monitor: &tauri::Monitor) -> isla_core::ProfileKey {
    let size = monitor.size();
    isla_core::ProfileKey {
        platform: isla_core::ProfilePlatform::Desktop,
        display_id: monitor.name().cloned().unwrap_or_default(),
        width_px: size.width,
        height_px: size.height,
        orientation: isla_core::Orientation::from_size(size.width, size.height),
        scale_percent: ((monitor.scale_factor() * 100.0).round() as u32).clamp(50, 500),
    }
}

fn place_window(window: &WebviewWindow, config: &IslandConfig) -> tauri::Result<()> {
    let Some(monitor) = target_monitor(window, config)? else {
        return Ok(());
    };
    let (offset_x, offset_y) = isla_core::desktop_offsets(config, &monitor_profile_key(&monitor));
    let scale = monitor.scale_factor();
    let size = window.outer_size()?;
    let width = f64::from(size.width) / window.scale_factor()?;
    // En Linux una ventana sin mapear mide 0: se usa el ancho de `tauri.conf.json`.
    #[cfg(target_os = "linux")]
    let width = if width > 1.0 { width } else { 420.0 };
    let x = f64::from(monitor.position().x) / scale
        + (f64::from(monitor.size().width) / scale - width) / 2.0
        + offset_x;
    let y = f64::from(monitor.position().y) / scale + offset_y;
    // En una superficie layer-shell la posición se da por márgenes dentro del monitor.
    #[cfg(target_os = "linux")]
    if platform::linux::window::active() {
        let local_x = (f64::from(monitor.size().width) / scale - width) / 2.0 + offset_x;
        platform::linux::window::place(window, local_x, offset_y);
        return Ok(());
    }
    window.set_position(tauri::LogicalPosition::new(x, y))
}

/// Desplazamiento (x, y) de la isla en el monitor actual, leído de su perfil.
#[tauri::command]
fn get_island_offset(state: tauri::State<'_, Arc<AppState>>) -> Result<(f64, f64), String> {
    let config = state.config.lock().map_err(|e| e.to_string())?.clone();
    let window = state
        .app
        .get_webview_window("island")
        .ok_or("No hay ventana de la isla")?;
    let monitor = target_monitor(&window, &config)
        .map_err(|e| e.to_string())?
        .ok_or("No hay monitor")?;
    Ok(isla_core::desktop_offsets(
        &config,
        &monitor_profile_key(&monitor),
    ))
}

/// Guarda el desplazamiento en el perfil del monitor actual y recoloca la isla.
#[tauri::command]
fn set_island_offset(
    x: f64,
    y: f64,
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<(f64, f64), String> {
    let mut config = state.config.lock().map_err(|e| e.to_string())?.clone();
    let window = state
        .app
        .get_webview_window("island")
        .ok_or("No hay ventana de la isla")?;
    let monitor = target_monitor(&window, &config)
        .map_err(|e| e.to_string())?
        .ok_or("No hay monitor")?;
    isla_core::set_desktop_offsets(&mut config, monitor_profile_key(&monitor), x, y)
        .map_err(|e| e.to_string())?;
    apply_config(config, state.inner())?;
    Ok((x, y))
}

/// Activa el inicio con el sistema solo la primera vez; si después se quita
/// del sistema, no se vuelve a activar.
fn enable_autostart_once(app: &tauri::AppHandle, config_dir: &std::path::Path) {
    use tauri_plugin_autostart::ManagerExt;
    let marker = config_dir.join("autostart-initialized");
    if marker.exists() {
        return;
    }
    match app.autolaunch().enable() {
        Ok(()) => {
            let _ = fs::create_dir_all(config_dir);
            let _ = fs::write(&marker, "1");
        }
        Err(error) => eprintln!("No se pudo activar el inicio con el sistema: {error}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    let Some(state) = app.try_state::<Arc<AppState>>() else {
                        return;
                    };
                    let Ok(config) = state.config.lock() else {
                        return;
                    };
                    let keys = &config.desktop.shortcuts;
                    let is = |text: &str| text.parse::<Shortcut>().is_ok_and(|s| &s == shortcut);
                    let panel = if is(&keys.launcher) {
                        ("launcher", "Lanzador")
                    } else if is(&keys.clipboard) {
                        ("clipboard", "Portapapeles")
                    } else if is(&keys.settings) {
                        ("settings", "Ajustes")
                    } else if is(&keys.clock) {
                        ("clock", "Hora y fecha")
                    } else {
                        ("controls", "Controles")
                    };
                    drop(config);
                    show_panel(app, panel.0, panel.1);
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
                engine: Mutex::new({
                    let mut engine = Engine::new(config.behavior.clone());
                    engine.set_events(config.events.clone(), now_ms());
                    engine
                }),
                config: Mutex::new(config.clone()),
                config_path,
                app: app.handle().clone(),
                timer: Arc::new(TimerControl::new()),
            });
            app.manage(Arc::clone(&state));
            if let Err(error) = register_shortcuts(app.handle(), &config.desktop.shortcuts) {
                eprintln!("{error}");
            }
            let tools = Arc::new(Tools {
                clip: Mutex::new(clipboard::load(&config_dir.join("clipboard.json"))),
                clip_path: config_dir.join("clipboard.json"),
                launcher_path: config_dir.join("launcher.json"),
            });
            app.manage(Arc::clone(&tools));
            app.manage(Arc::new(comidas::ComidasState::load(
                config_dir.join("comidas.json"),
            )));
            enable_autostart_once(app.handle(), &config_dir);
            start_timer(&state);
            start_theme_listener(app.handle().clone());
            let window = app.get_webview_window("island").expect("island window");
            place_window(&window, &config)?;
            // En Linux la región de entrada la gestiona `platform::linux::window` (cápsula
            // sensible al ratón); pedirla vacía aquí se procesa tarde y rompe la conversión
            // a superficie layer-shell.
            #[cfg(not(target_os = "linux"))]
            window.set_ignore_cursor_events(true)?;
            #[cfg(target_os = "linux")]
            if platform::linux::window::setup(app.handle(), &window) {
                place_window(&window, &config)?;
            }
            #[cfg(windows)]
            {
                platform::windows::hover::start(app.handle().clone(), window.clone());
                platform::windows::media::start(app.handle().clone());
                platform::windows::battery::start(app.handle().clone());
                platform::windows::privacy::start(app.handle().clone());
                platform::windows::devices::start(app.handle().clone());
                platform::windows::downloads::start(app.handle().clone());
                platform::windows::notifications::start(app.handle().clone());
                let watched = Arc::clone(&tools);
                let notifier = app.handle().clone();
                if let Some(text) = clipboard::read_text()
                    && let Ok(mut history) = tools.clip.lock()
                    && history.push(text, now_ms())
                {
                    let _ = clipboard::save(&history, &tools.clip_path);
                }
                clipboard::listen(move |text| {
                    if let Ok(mut history) = watched.clip.lock()
                        && history.push(text, now_ms())
                    {
                        let _ = clipboard::save(&history, &watched.clip_path);
                        let _ = notifier.emit("island://clipboard", ());
                    }
                });
            }
            #[cfg(target_os = "macos")]
            platform::macos::start(app.handle().clone());
            #[cfg(target_os = "linux")]
            platform::linux::start(app.handle().clone());
            emit_theme(app.handle(), &config);
            comidas::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            island_input,
            island_select,
            push_demo_event,
            preview_event,
            get_snapshot,
            media_control,
            get_artworks,
            get_config,
            set_config,
            get_island_offset,
            set_island_offset,
            get_theme,
            list_monitors,
            get_levels,
            set_level,
            get_app_volumes,
            set_app_volume,
            export_config,
            import_config,
            pick_launch_file,
            launcher_list,
            launcher_add,
            launcher_remove,
            launcher_launch,
            clipboard_list,
            clipboard_pin,
            clipboard_remove,
            clipboard_clear,
            clipboard_copy,
            open_panel,
            comidas::comidas_status,
            comidas::comidas_save_settings,
            comidas::comidas_connect,
            comidas::comidas_send_code,
            comidas::comidas_sign_in,
            comidas::comidas_sign_out,
            comidas::comidas_action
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
