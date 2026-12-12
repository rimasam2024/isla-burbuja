//! Puente UniFFI de `Comidas` para Android (y futuro iOS). Las llamadas
//! bloquean: Kotlin debe hacerlas fuera del hilo principal.

use std::sync::{Arc, Mutex};

use crate::comidas::{self, ComidasData};
use crate::comidas_net::{self, Client, ComidasError, Realtime, Session};
use crate::protocol::Card;

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ComidasFfiError {
    /// Credenciales o sesión no válidas: hay que volver a iniciar sesión.
    #[error("{0}")]
    Auth(String),
    #[error("{0}")]
    Failed(String),
}

impl From<ComidasError> for ComidasFfiError {
    fn from(e: ComidasError) -> Self {
        match e {
            ComidasError::Auth(m) => Self::Auth(m),
            ComidasError::NoSession => Self::Auth("sin sesión".into()),
            other => Self::Failed(other.to_string()),
        }
    }
}

/// URL de Supabase y clave publicable descubiertas desde la PWA.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ComidasConnection {
    pub url: String,
    pub key: String,
}

/// Lee la configuración pública de la PWA a partir de su dirección.
#[uniffi::export]
pub fn comidas_discover(app_url: String) -> Result<ComidasConnection, ComidasFfiError> {
    let (url, key) = comidas_net::discover(&app_url)?;
    Ok(ComidasConnection { url, key })
}

/// Aviso de que cambió algo en la nube (se llama desde un hilo propio).
#[uniffi::export(with_foreign)]
pub trait ComidasListener: Send + Sync {
    fn changed(&self);
}

#[derive(uniffi::Object)]
pub struct ComidasHub {
    client: Mutex<Client>,
    data: Mutex<Option<ComidasData>>,
    realtime: Mutex<Option<Realtime>>,
    token: Arc<Mutex<String>>,
}

fn json_of(s: &Session) -> Result<String, ComidasFfiError> {
    serde_json::to_string(s).map_err(|e| ComidasFfiError::Failed(e.to_string()))
}

impl ComidasHub {
    fn client(&self) -> Result<std::sync::MutexGuard<'_, Client>, ComidasFfiError> {
        self.client
            .lock()
            .map_err(|_| ComidasFfiError::Failed("estado corrupto".into()))
    }
}

#[uniffi::export]
impl ComidasHub {
    #[uniffi::constructor]
    pub fn new(url: String, key: String) -> Result<Arc<Self>, ComidasFfiError> {
        Ok(Arc::new(Self {
            client: Mutex::new(Client::new(&url, &key)?),
            data: Mutex::new(None),
            realtime: Mutex::new(None),
            token: Arc::new(Mutex::new(String::new())),
        }))
    }

    pub fn send_code(&self, email: String) -> Result<(), ComidasFfiError> {
        Ok(self.client()?.send_otp(&email)?)
    }

    /// Devuelve la sesión en JSON para guardarla en el almacén seguro.
    pub fn sign_in_password(
        &self,
        email: String,
        password: String,
    ) -> Result<String, ComidasFfiError> {
        json_of(&self.client()?.sign_in_password(&email, &password)?)
    }

    pub fn verify_code(&self, email: String, code: String) -> Result<String, ComidasFfiError> {
        json_of(&self.client()?.verify_otp(&email, &code)?)
    }

    /// Restaura una sesión guardada con anterioridad.
    pub fn restore_session(&self, json: String) -> Result<(), ComidasFfiError> {
        let s: Session =
            serde_json::from_str(&json).map_err(|e| ComidasFfiError::Failed(e.to_string()))?;
        self.client()?.set_session(s);
        Ok(())
    }

    /// Sesión vigente (puede haberse renovado); guárdala tras cada sincronización.
    pub fn session_json(&self) -> Result<Option<String>, ComidasFfiError> {
        self.client()?.session().map(json_of).transpose()
    }

    /// Descarga los datos y devuelve las tarjetas de hoy (`today` = días desde 1970).
    pub fn sync_cards(&self, today: i64) -> Result<Vec<Card>, ComidasFfiError> {
        let data = self.client()?.fetch()?;
        let access = self.client()?.session().map(|s| s.access_token.clone());
        if let (Some(a), Ok(mut t)) = (access, self.token.lock()) {
            *t = a;
        }
        let cards = comidas::build_cards(&data, today);
        if let Ok(mut d) = self.data.lock() {
            *d = Some(data);
        }
        Ok(cards)
    }

    /// Registra el plato de hoy (`slot` = `comida` o `cena`); devuelve su nombre.
    pub fn mark_cooked(
        &self,
        slot: String,
        today: i64,
        day_iso: String,
    ) -> Result<String, ComidasFfiError> {
        let recipe = self
            .data
            .lock()
            .ok()
            .and_then(|d| {
                d.as_ref()
                    .and_then(|d| d.plans.iter().find_map(|p| p.meals_on(today)))
            })
            .map(|m| m[usize::from(slot == "cena")].clone())
            .filter(|r| !r.is_empty())
            .ok_or_else(|| ComidasFfiError::Failed("No hay plato para hoy".into()))?;
        self.client()?.mark_cooked(&recipe, &day_iso)?;
        Ok(recipe)
    }

    /// Empieza a escuchar cambios en vivo (tras `sync_cards`).
    pub fn start_realtime(
        &self,
        listener: Arc<dyn ComidasListener>,
    ) -> Result<(), ComidasFfiError> {
        let (base, key, hid) = {
            let c = self.client()?;
            let hid = c
                .household_id()
                .ok_or_else(|| ComidasFfiError::Failed("sincroniza antes de escuchar".into()))?
                .to_string();
            (c.base_url().to_string(), c.api_key().to_string(), hid)
        };
        let rt = comidas_net::spawn_realtime(base, key, hid, Arc::clone(&self.token), move || {
            listener.changed()
        });
        if let Ok(mut slot) = self.realtime.lock() {
            *slot = Some(rt);
        }
        Ok(())
    }

    pub fn stop_realtime(&self) {
        if let Ok(mut slot) = self.realtime.lock() {
            *slot = None;
        }
    }

    pub fn sign_out(&self) {
        self.stop_realtime();
        if let Ok(mut c) = self.client.lock() {
            c.sign_out();
        }
        if let Ok(mut d) = self.data.lock() {
            *d = None;
        }
    }
}
