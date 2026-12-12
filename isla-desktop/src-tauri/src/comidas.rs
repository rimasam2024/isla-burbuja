//! Módulo `Comidas` del escritorio: sesión, sincronización y tarjetas en la isla.
//!
//! Sin sesión o con el módulo desactivado no se hace ninguna llamada de red.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Datelike, Local, TimeZone};
use isla_core::IslandEvent;
use isla_core::comidas::{self, ComidasData};
use isla_core::comidas_net::{Client, ComidasError, Realtime, Session, spawn_realtime};
use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    pub enabled: bool,
    /// URL del proyecto Supabase (cada usuario puede usar el suyo).
    pub url: String,
    /// Clave publicable (pública por diseño; la protección es la RLS).
    pub key: String,
    /// URL de la PWA de Comidas, para la acción «Abrir».
    pub app_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub settings: Settings,
    pub signed_in: bool,
    pub email: String,
    pub message: String,
}

#[derive(Default)]
struct Inner {
    settings: Settings,
    client: Option<Client>,
    data: Option<ComidasData>,
    shown: HashSet<String>,
    realtime: Option<Realtime>,
    message: String,
    /// Sube cada vez que se cambia o se borra el cliente (invalida un `sync` en curso).
    epoch: u64,
    /// Hay un `sync` con el cliente fuera del candado.
    syncing: bool,
    /// Llegó otra petición mientras `syncing`: repetir al terminar.
    again: bool,
}

pub struct ComidasState {
    path: PathBuf,
    inner: Mutex<Inner>,
    token: Arc<Mutex<String>>,
    pending: AtomicBool,
}

// ----- Almacén seguro de la sesión -----

#[cfg(any(windows, target_os = "macos"))]
mod secret {
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new("isla-burbuja", "comidas").map_err(|e| e.to_string())
    }
    pub fn load() -> Option<String> {
        entry().ok()?.get_password().ok()
    }
    pub fn save(value: &str) -> Result<(), String> {
        entry()?.set_password(value).map_err(|e| e.to_string())
    }
    pub fn clear() {
        if let Ok(e) = entry() {
            let _ = e.delete_credential();
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod secret {
    pub fn load() -> Option<String> {
        None
    }
    pub fn save(_: &str) -> Result<(), String> {
        Err("almacén seguro no disponible en esta plataforma".into())
    }
    pub fn clear() {}
}

fn epoch_day() -> i64 {
    i64::from(Local::now().date_naive().num_days_from_ce()) - 719_163
}

fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn state(app: &tauri::AppHandle) -> Option<Arc<ComidasState>> {
    app.try_state::<Arc<ComidasState>>()
        .map(|s| Arc::clone(s.inner()))
}

fn configured(s: &Settings) -> bool {
    s.enabled && s.url.starts_with("https://") && !s.key.trim().is_empty()
}

impl ComidasState {
    pub fn load(path: PathBuf) -> Self {
        let settings = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self {
            path,
            inner: Mutex::new(Inner {
                settings,
                ..Inner::default()
            }),
            token: Arc::new(Mutex::new(String::new())),
            pending: AtomicBool::new(false),
        }
    }
}

/// Arranque: restaura la sesión guardada y sincroniza (en segundo plano).
pub fn start(app: &tauri::AppHandle) {
    let Some(st) = state(app) else { return };
    if let Ok(mut inner) = st.inner.lock() {
        connect_stored(&mut inner);
    }
    schedule_sync(app);
    // Al cambiar de día las tarjetas cambian aunque no haya cambios en la nube.
    let handle = app.clone();
    std::thread::spawn(move || {
        loop {
            let now = Local::now();
            let next = (now.date_naive() + chrono::Days::new(1))
                .and_hms_opt(0, 0, 5)
                .and_then(|t| Local.from_local_datetime(&t).earliest());
            let secs = next.map_or(3600, |n| (n - now).num_seconds().clamp(60, 86_400));
            std::thread::sleep(Duration::from_secs(secs as u64));
            schedule_sync(&handle);
        }
    });
}

/// Crea el cliente con la sesión guardada, si hay ajustes válidos.
fn connect_stored(inner: &mut Inner) {
    inner.client = None;
    if !configured(&inner.settings) {
        return;
    }
    let Ok(mut client) = Client::new(&inner.settings.url, &inner.settings.key) else {
        return;
    };
    if let Some(session) = secret::load().and_then(|t| serde_json::from_str::<Session>(&t).ok()) {
        client.set_session(session);
        inner.client = Some(client);
    }
}

/// Pide una sincronización; las ráfagas de cambios se funden en una.
pub fn schedule_sync(app: &tauri::AppHandle) {
    let Some(st) = state(app) else { return };
    if st.pending.swap(true, Ordering::AcqRel) {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        if let Some(st) = state(&handle) {
            st.pending.store(false, Ordering::Release);
        }
        sync(&handle);
    });
}

fn dismiss_all(app: &tauri::AppHandle, inner: &mut Inner) {
    for id in inner.shown.drain() {
        crate::ingest(app, IslandEvent::Dismiss { id });
    }
}

fn sync(app: &tauri::AppHandle) {
    let Some(st) = state(app) else { return };
    // El cliente sale del candado mientras dura la red, para no bloquear la interfaz.
    let (mut client, epoch) = {
        let Ok(mut inner) = st.inner.lock() else {
            return;
        };
        let inner = &mut *inner;
        if inner.syncing {
            inner.again = true;
            return;
        }
        if !configured(&inner.settings) || inner.client.is_none() {
            inner.realtime = None;
            dismiss_all(app, inner);
            return;
        }
        inner.syncing = true;
        (inner.client.take(), inner.epoch)
    };
    let Some(c) = client.as_mut() else { return };
    let fetched = c.fetch();
    let persisted = c.session().cloned();
    let Ok(mut inner) = st.inner.lock() else {
        return;
    };
    let inner = &mut *inner;
    if inner.epoch != epoch {
        return; // mientras tanto cambió la sesión o los ajustes
    }
    match fetched {
        Ok(data) => {
            inner.message.clear();
            if let Some(s) = &persisted {
                if let Ok(mut t) = st.token.lock() {
                    t.clone_from(&s.access_token);
                }
                if let Ok(json) = serde_json::to_string(s) {
                    let _ = secret::save(&json);
                }
            }
            if inner.realtime.is_none()
                && let Some(c) = client.as_ref()
                && let Some(hid) = c.household_id()
            {
                let handle = app.clone();
                inner.realtime = Some(spawn_realtime(
                    c.base_url().to_string(),
                    c.api_key().to_string(),
                    hid.to_string(),
                    Arc::clone(&st.token),
                    move || schedule_sync(&handle),
                ));
            }
            inner.client = client;
            let cards = comidas::build_cards(&data, epoch_day());
            let ids: HashSet<String> = cards.iter().map(|c| c.id.clone()).collect();
            for stale in inner.shown.difference(&ids).cloned().collect::<Vec<_>>() {
                crate::ingest(app, IslandEvent::Dismiss { id: stale });
            }
            for card in cards {
                crate::ingest(app, IslandEvent::Provider { card });
            }
            inner.shown = ids;
            inner.data = Some(data);
        }
        Err(ComidasError::Auth(_) | ComidasError::NoSession) => {
            inner.message = "La sesión ha caducado; vuelve a iniciar sesión".into();
            inner.realtime = None;
            secret::clear();
            dismiss_all(app, inner);
        }
        Err(e) => {
            inner.message = e.to_string();
            inner.client = client;
        }
    }
}

// ----- Comandos -----

fn status_of(inner: &Inner) -> Status {
    let session = inner.client.as_ref().and_then(Client::session);
    Status {
        settings: inner.settings.clone(),
        signed_in: session.is_some(),
        email: session.map(|s| s.email.clone()).unwrap_or_default(),
        message: inner.message.clone(),
    }
}

fn with_state(app: &tauri::AppHandle) -> Result<Arc<ComidasState>, String> {
    state(app).ok_or_else(|| "Comidas no está iniciado".to_string())
}

#[tauri::command]
pub async fn comidas_status(app: tauri::AppHandle) -> Result<Status, String> {
    let st = with_state(&app)?;
    let inner = st.inner.lock().map_err(|e| e.to_string())?;
    Ok(status_of(&inner))
}

#[tauri::command]
pub async fn comidas_save_settings(
    app: tauri::AppHandle,
    settings: Settings,
) -> Result<Status, String> {
    let st = with_state(&app)?;
    let url = settings.url.trim().trim_end_matches('/').to_string();
    let app_url = settings.app_url.trim().to_string();
    if !url.is_empty() && !url.starts_with("https://") {
        return Err("La URL de Supabase debe empezar por https://".into());
    }
    if !app_url.is_empty() && !app_url.starts_with("https://") {
        return Err("La URL de la PWA debe empezar por https://".into());
    }
    let settings = Settings {
        enabled: settings.enabled,
        url,
        key: settings.key.trim().to_string(),
        app_url,
    };
    {
        let mut inner = st.inner.lock().map_err(|e| e.to_string())?;
        let moved = inner.settings.url != settings.url || inner.settings.key != settings.key;
        let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
        if let Some(parent) = st.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&st.path, json).map_err(|e| e.to_string())?;
        inner.settings = settings;
        inner.epoch += 1;
        if moved {
            secret::clear();
            inner.client = None;
        }
        inner.realtime = None;
        if configured(&inner.settings) {
            if inner.client.is_none() {
                connect_stored(&mut inner);
            }
        } else {
            dismiss_all(&app, &mut inner);
        }
    }
    schedule_sync(&app);
    let inner = st.inner.lock().map_err(|e| e.to_string())?;
    Ok(status_of(&inner))
}

/// Alta sencilla: a partir de la dirección de la PWA descubre la URL de Supabase y la clave.
#[tauri::command]
pub async fn comidas_connect(app: tauri::AppHandle, app_url: String) -> Result<Status, String> {
    let (url, key) = isla_core::comidas_net::discover(&app_url).map_err(|e| e.to_string())?;
    comidas_save_settings(
        app,
        Settings {
            enabled: true,
            url,
            key,
            app_url,
        },
    )
    .await
}

/// Envía un código de un solo uso al correo.
#[tauri::command]
pub async fn comidas_send_code(app: tauri::AppHandle, email: String) -> Result<(), String> {
    let st = with_state(&app)?;
    let (url, key) = {
        let inner = st.inner.lock().map_err(|e| e.to_string())?;
        (inner.settings.url.clone(), inner.settings.key.clone())
    };
    let mut client = Client::new(&url, &key).map_err(|e| e.to_string())?;
    client.send_otp(&email).map_err(|e| e.to_string())
}

/// Inicia sesión con código (`method = "code"`) o con contraseña.
#[tauri::command]
pub async fn comidas_sign_in(
    app: tauri::AppHandle,
    email: String,
    secret_value: String,
    method: String,
) -> Result<Status, String> {
    let st = with_state(&app)?;
    let (url, key) = {
        let inner = st.inner.lock().map_err(|e| e.to_string())?;
        (inner.settings.url.clone(), inner.settings.key.clone())
    };
    let mut client = Client::new(&url, &key).map_err(|e| e.to_string())?;
    let session = if method == "code" {
        client.verify_otp(&email, &secret_value)
    } else {
        client.sign_in_password(&email, &secret_value)
    }
    .map_err(|e| e.to_string())?;
    secret::save(&serde_json::to_string(&session).map_err(|e| e.to_string())?)?;
    {
        let mut inner = st.inner.lock().map_err(|e| e.to_string())?;
        inner.client = Some(client);
        inner.epoch += 1;
        inner.realtime = None;
        inner.message.clear();
    }
    schedule_sync(&app);
    let inner = st.inner.lock().map_err(|e| e.to_string())?;
    Ok(status_of(&inner))
}

#[tauri::command]
pub async fn comidas_sign_out(app: tauri::AppHandle) -> Result<Status, String> {
    let st = with_state(&app)?;
    let mut inner = st.inner.lock().map_err(|e| e.to_string())?;
    secret::clear();
    if let Some(c) = inner.client.as_mut() {
        c.sign_out();
    }
    inner.client = None;
    inner.epoch += 1;
    inner.realtime = None;
    inner.data = None;
    inner.message.clear();
    dismiss_all(&app, &mut inner);
    Ok(status_of(&inner))
}

/// Acciones de las tarjetas: `open` y `cooked:<comida|cena>`.
#[tauri::command]
pub async fn comidas_action(app: tauri::AppHandle, action: String) -> Result<String, String> {
    let st = with_state(&app)?;
    if action == comidas::ACTION_OPEN {
        let url = st
            .inner
            .lock()
            .map_err(|e| e.to_string())?
            .settings
            .app_url
            .clone();
        if url.is_empty() {
            return Err("Indica la URL de la PWA en los ajustes de Comidas".into());
        }
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .open_url(url, None::<&str>)
            .map_err(|e| e.to_string())?;
        return Ok(String::new());
    }
    let Some(slot) = action.strip_prefix(comidas::ACTION_COOKED_PREFIX) else {
        return Err("Acción desconocida".into());
    };
    let idx = usize::from(slot == "cena");
    let mut inner = st.inner.lock().map_err(|e| e.to_string())?;
    let recipe = inner
        .data
        .as_ref()
        .and_then(|d| d.plans.iter().find_map(|p| p.meals_on(epoch_day())))
        .map(|m| m[idx].clone())
        .filter(|r| !r.is_empty())
        .ok_or("No hay plato para hoy")?;
    let client = inner.client.as_mut().ok_or("Sin sesión")?;
    client
        .mark_cooked(&recipe, &today_iso())
        .map_err(|e| e.to_string())?;
    Ok(format!("Marcado: {recipe}"))
}
