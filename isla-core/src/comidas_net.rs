//! Cliente de red de `Comidas`: Supabase Auth (contraseña u OTP), PostgREST y
//! Realtime. Bloqueante; el llamante lo ejecuta en su propio hilo.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::comidas::{ComidasData, Household, Leftover, PlanRow};

#[derive(Debug, thiserror::Error)]
pub enum ComidasError {
    #[error("sin configurar")]
    NotConfigured,
    #[error("sin sesión")]
    NoSession,
    #[error("red: {0}")]
    Network(String),
    #[error("{0}")]
    Auth(String),
    #[error("servidor ({status}): {msg}")]
    Http { status: u16, msg: String },
    #[error("respuesta no válida: {0}")]
    Parse(String),
}

/// Sesión de Supabase Auth. Se guarda en el almacén seguro del sistema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    /// Segundos desde epoch en que caduca el `access_token`.
    pub expires_at: u64,
    pub user_id: String,
    #[serde(default)]
    pub email: String,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[allow(deprecated)]
fn init_tls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

pub struct Client {
    base: String,
    key: String,
    agent: ureq::Agent,
    session: Option<Session>,
    household_id: Option<String>,
}

impl Client {
    /// `url` es la URL del proyecto Supabase; `key` su clave publicable.
    pub fn new(url: &str, key: &str) -> Result<Self, ComidasError> {
        let base = url.trim().trim_end_matches('/').to_string();
        if !base.starts_with("https://") || key.trim().is_empty() {
            return Err(ComidasError::NotConfigured);
        }
        init_tls();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        Ok(Self {
            base,
            key: key.trim().to_string(),
            agent,
            session: None,
            household_id: None,
        })
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn set_session(&mut self, session: Session) {
        self.session = Some(session);
    }

    pub fn sign_out(&mut self) {
        self.session = None;
        self.household_id = None;
    }

    pub fn household_id(&self) -> Option<&str> {
        self.household_id.as_deref()
    }

    pub fn base_url(&self) -> &str {
        &self.base
    }

    pub fn api_key(&self) -> &str {
        &self.key
    }

    // ----- Auth -----

    /// Envía un código por correo. No crea usuarios nuevos.
    pub fn send_otp(&mut self, email: &str) -> Result<(), ComidasError> {
        let body = json!({"email": email.trim(), "create_user": false});
        self.post("/auth/v1/otp", &body, None, &[]).map(|_| ())
    }

    pub fn verify_otp(&mut self, email: &str, code: &str) -> Result<Session, ComidasError> {
        let body = json!({"type": "email", "email": email.trim(), "token": code.trim()});
        let v = self.post("/auth/v1/verify", &body, None, &[])?;
        self.store_session(&v)
    }

    pub fn sign_in_password(
        &mut self,
        email: &str,
        password: &str,
    ) -> Result<Session, ComidasError> {
        let body = json!({"email": email.trim(), "password": password});
        let v = self.post("/auth/v1/token?grant_type=password", &body, None, &[])?;
        self.store_session(&v)
    }

    pub fn refresh(&mut self) -> Result<Session, ComidasError> {
        let rt = self
            .session
            .as_ref()
            .ok_or(ComidasError::NoSession)?
            .refresh_token
            .clone();
        let body = json!({"refresh_token": rt});
        let v = self.post("/auth/v1/token?grant_type=refresh_token", &body, None, &[])?;
        self.store_session(&v)
    }

    fn store_session(&mut self, v: &Value) -> Result<Session, ComidasError> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let access =
            s("access_token").ok_or_else(|| ComidasError::Parse("sin access_token".into()))?;
        let refresh =
            s("refresh_token").ok_or_else(|| ComidasError::Parse("sin refresh_token".into()))?;
        let expires_at = v
            .get("expires_at")
            .and_then(Value::as_u64)
            .unwrap_or_else(|| {
                unix_now() + v.get("expires_in").and_then(Value::as_u64).unwrap_or(3600)
            });
        let user = v.get("user");
        let user_id = user
            .and_then(|u| u.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| self.session.as_ref().map(|x| x.user_id.clone()))
            .ok_or_else(|| ComidasError::Parse("sin usuario".into()))?;
        let email = user
            .and_then(|u| u.get("email"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| self.session.as_ref().map(|x| x.email.clone()))
            .unwrap_or_default();
        let session = Session {
            access_token: access,
            refresh_token: refresh,
            expires_at,
            user_id,
            email,
        };
        self.session = Some(session.clone());
        Ok(session)
    }

    /// Renueva el token si caduca en menos de un minuto.
    fn ensure_fresh(&mut self) -> Result<String, ComidasError> {
        let s = self.session.as_ref().ok_or(ComidasError::NoSession)?;
        if s.expires_at <= unix_now() + 60 {
            self.refresh()?;
        }
        Ok(self
            .session
            .as_ref()
            .ok_or(ComidasError::NoSession)?
            .access_token
            .clone())
    }

    // ----- HTTP -----

    fn finish(mut resp: ureq::http::Response<ureq::Body>) -> Result<Value, ComidasError> {
        let status = resp.status().as_u16();
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| ComidasError::Network(e.to_string()))?;
        if (200..300).contains(&status) {
            if text.trim().is_empty() {
                return Ok(Value::Null);
            }
            return serde_json::from_str(&text).map_err(|e| ComidasError::Parse(e.to_string()));
        }
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| {
                ["error_description", "msg", "message", "error"]
                    .iter()
                    .find_map(|k| v.get(*k).and_then(Value::as_str).map(str::to_string))
            })
            .unwrap_or(text);
        if status == 400 || status == 401 || status == 403 || status == 422 {
            if status == 401 {
                return Err(ComidasError::Http { status, msg });
            }
            return Err(ComidasError::Auth(msg));
        }
        Err(ComidasError::Http { status, msg })
    }

    fn post(
        &self,
        path: &str,
        body: &Value,
        token: Option<&str>,
        extra: &[(&str, &str)],
    ) -> Result<Value, ComidasError> {
        let url = format!("{}{}", self.base, path);
        let mut req = self.agent.post(&url).header("apikey", &self.key).header(
            "Authorization",
            format!("Bearer {}", token.unwrap_or(&self.key)),
        );
        for (k, v) in extra {
            req = req.header(*k, *v);
        }
        let resp = req
            .send_json(body)
            .map_err(|e| ComidasError::Network(e.to_string()))?;
        Self::finish(resp)
    }

    fn get(&self, path: &str, token: &str) -> Result<Value, ComidasError> {
        let url = format!("{}{}", self.base, path);
        let resp = self
            .agent
            .get(&url)
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(|e| ComidasError::Network(e.to_string()))?;
        Self::finish(resp)
    }

    /// GET autenticado; si el servidor responde 401 renueva la sesión y reintenta una vez.
    fn rest_get(&mut self, path: &str) -> Result<Value, ComidasError> {
        let token = self.ensure_fresh()?;
        match self.get(path, &token) {
            Err(ComidasError::Http { status: 401, .. }) => {
                self.refresh()?;
                let token = self.ensure_fresh()?;
                self.get(path, &token)
            }
            other => other,
        }
    }

    // ----- Datos -----

    /// Lee casa, planes y sobras de la casa del usuario.
    pub fn fetch(&mut self) -> Result<ComidasData, ComidasError> {
        let uid = self
            .session
            .as_ref()
            .ok_or(ComidasError::NoSession)?
            .user_id
            .clone();
        let members = self.rest_get(&format!(
            "/rest/v1/household_members?select=household_id&user_id=eq.{uid}&limit=1"
        ))?;
        let hid = members
            .get(0)
            .and_then(|m| m.get("household_id"))
            .and_then(Value::as_str)
            .ok_or_else(|| ComidasError::Parse("el usuario no pertenece a ninguna casa".into()))?
            .to_string();
        self.household_id = Some(hid.clone());

        let hh = self.rest_get(&format!(
            "/rest/v1/households?select=id,name,shop_day,shop_summary&id=eq.{hid}"
        ))?;
        let household: Household = serde_json::from_value(
            hh.get(0)
                .cloned()
                .ok_or_else(|| ComidasError::Parse("casa no encontrada".into()))?,
        )
        .map_err(|e| ComidasError::Parse(e.to_string()))?;

        let plans: Vec<PlanRow> = serde_json::from_value(self.rest_get(&format!(
            "/rest/v1/meal_plans?select=id,kind,start_date,plan&household_id=eq.{hid}&order=start_date.desc"
        ))?)
        .map_err(|e| ComidasError::Parse(e.to_string()))?;

        let leftovers: Vec<Leftover> = serde_json::from_value(self.rest_get(&format!(
            "/rest/v1/leftovers?select=id,recipe,place,expires_on&household_id=eq.{hid}&order=expires_on.asc"
        ))?)
        .map_err(|e| ComidasError::Parse(e.to_string()))?;

        Ok(ComidasData {
            household,
            plans,
            leftovers,
        })
    }

    /// Registra un plato como cocinado (`day` = `AAAA-MM-DD`).
    pub fn mark_cooked(&mut self, recipe: &str, day: &str) -> Result<(), ComidasError> {
        let hid = self.household_id.clone().ok_or(ComidasError::NoSession)?;
        let uid = self
            .session
            .as_ref()
            .ok_or(ComidasError::NoSession)?
            .user_id
            .clone();
        let body = json!({"household_id": hid, "user_id": uid, "recipe": recipe, "day": day});
        let token = self.ensure_fresh()?;
        self.post(
            "/rest/v1/cooked_log",
            &body,
            Some(&token),
            &[("Prefer", "return=minimal")],
        )
        .map(|_| ())
    }
}

// ----- Realtime -----

/// Suscripción en vivo; se detiene al soltarla.
pub struct Realtime {
    stop: Arc<AtomicBool>,
}

impl Drop for Realtime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type Socket = tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>;

fn set_read_timeout(ws: &mut Socket, d: Duration) {
    use tungstenite::stream::MaybeTlsStream;
    match ws.get_mut() {
        MaybeTlsStream::Plain(s) => {
            let _ = s.set_read_timeout(Some(d));
        }
        MaybeTlsStream::Rustls(s) => {
            let _ = s.get_mut().set_read_timeout(Some(d));
        }
        _ => {}
    }
}

fn ws_send(
    ws: &mut Socket,
    topic: &str,
    event: &str,
    payload: Value,
    r: u64,
) -> Result<(), tungstenite::Error> {
    let msg = json!({"topic": topic, "event": event, "payload": payload, "ref": r.to_string(), "join_ref": "1"});
    ws.send(tungstenite::Message::text(msg.to_string()))
}

/// Un ciclo de conexión: devuelve cuando se corta o se pide parar.
fn realtime_session(
    base: &str,
    key: &str,
    household_id: &str,
    token: &Mutex<String>,
    stop: &AtomicBool,
    on_change: &(dyn Fn() + Send + Sync),
) -> Result<(), String> {
    let host = base.trim_start_matches("https://");
    let url = format!("wss://{host}/realtime/v1/websocket?apikey={key}&vsn=1.0.0");
    let (mut ws, _) = tungstenite::connect(url.as_str()).map_err(|e| e.to_string())?;
    set_read_timeout(&mut ws, Duration::from_secs(1));

    let topic = "realtime:isla-comidas";
    let mut sent_token = token.lock().map(|t| t.clone()).unwrap_or_default();
    let tables = [
        ("meal_plans", format!("household_id=eq.{household_id}")),
        ("households", format!("id=eq.{household_id}")),
        ("leftovers", format!("household_id=eq.{household_id}")),
    ];
    let changes: Vec<Value> = tables
        .iter()
        .map(|(t, f)| json!({"event": "*", "schema": "public", "table": t, "filter": f}))
        .collect();
    let join = json!({
        "config": {"broadcast": {"self": false}, "presence": {"key": ""}, "postgres_changes": changes, "private": false},
        "access_token": sent_token,
    });
    let mut r = 1u64;
    ws_send(&mut ws, topic, "phx_join", join, r).map_err(|e| e.to_string())?;

    let mut last_beat = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if last_beat.elapsed() >= Duration::from_secs(25) {
            r += 1;
            ws_send(&mut ws, "phoenix", "heartbeat", json!({}), r).map_err(|e| e.to_string())?;
            let current = token.lock().map(|t| t.clone()).unwrap_or_default();
            if current != sent_token {
                r += 1;
                ws_send(
                    &mut ws,
                    topic,
                    "access_token",
                    json!({"access_token": current}),
                    r,
                )
                .map_err(|e| e.to_string())?;
                sent_token = current;
            }
            last_beat = Instant::now();
        }
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else {
                    continue;
                };
                match v.get("event").and_then(Value::as_str) {
                    Some("postgres_changes") => on_change(),
                    Some("phx_reply")
                        if v["topic"] == topic && v["payload"]["status"] == "error" =>
                    {
                        return Err(format!("unión rechazada: {}", v["payload"]["response"]));
                    }
                    Some("phx_error" | "phx_close") => return Err("canal cerrado".into()),
                    _ => {}
                }
            }
            Ok(tungstenite::Message::Close(_)) => return Err("cerrado por el servidor".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    let _ = ws.close(None);
    Ok(())
}

/// Abre la suscripción Realtime en un hilo propio. `on_change` se llama ante
/// cada cambio y tras cada reconexión (para recuperar lo perdido).
/// `token` debe mantenerse al día con el `access_token` vigente.
pub fn spawn_realtime(
    base_url: String,
    api_key: String,
    household_id: String,
    token: Arc<Mutex<String>>,
    on_change: impl Fn() + Send + Sync + 'static,
) -> Realtime {
    init_tls();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    std::thread::spawn(move || {
        let mut wait = 2u64;
        while !flag.load(Ordering::Relaxed) {
            let started = Instant::now();
            let res = realtime_session(
                &base_url,
                &api_key,
                &household_id,
                &token,
                &flag,
                &on_change,
            );
            if flag.load(Ordering::Relaxed) {
                break;
            }
            if started.elapsed() > Duration::from_secs(60) {
                wait = 2;
            }
            let _ = res;
            for _ in 0..wait {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            wait = (wait * 2).min(30);
            on_change();
        }
    });
    Realtime { stop }
}

// ----- Alta sencilla -----

/// Extrae `(url, clave)` de un `config.js` de la PWA (`export const SUPABASE_URL='…'`).
pub fn parse_pwa_config(js: &str) -> Option<(String, String)> {
    let value_of = |name: &str| -> Option<String> {
        let rest = &js[js.find(name)? + name.len()..];
        let rest = rest[rest.find('=')? + 1..].trim_start();
        let quote = rest
            .chars()
            .next()
            .filter(|c| matches!(c, '\'' | '"' | '`'))?;
        let inner = &rest[1..];
        Some(inner[..inner.find(quote)?].trim().to_string())
    };
    let url = value_of("SUPABASE_URL")?.trim_end_matches('/').to_string();
    let key = value_of("SUPABASE_KEY")?;
    (url.starts_with("https://") && !key.is_empty()).then_some((url, key))
}

/// Descubre la URL de Supabase y la clave publicable a partir de la URL de la PWA.
pub fn discover(app_url: &str) -> Result<(String, String), ComidasError> {
    let mut base = app_url
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    if !base.starts_with("https://") {
        return Err(ComidasError::Auth(
            "La dirección de la PWA debe empezar por https://".into(),
        ));
    }
    if let Some(i) = base.rfind('/') {
        // Quita un archivo final (`index.html`), pero nunca el host.
        if i >= "https://".len() && base[i + 1..].contains('.') {
            base.truncate(i);
        }
    }
    let base = base.trim_end_matches('/');
    init_tls();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let mut resp = agent
        .get(format!("{base}/config.js"))
        .call()
        .map_err(|e| ComidasError::Network(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(ComidasError::Auth(
            "No encuentro la configuración en esa dirección".into(),
        ));
    }
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| ComidasError::Network(e.to_string()))?;
    parse_pwa_config(&text)
        .ok_or_else(|| ComidasError::Auth("Esa dirección no parece una PWA de Comidas".into()))
}
