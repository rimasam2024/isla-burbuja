//! Multimedia del sistema mediante SMTC (`GlobalSystemMediaTransportControls`).
//!
//! Basado en eventos: se registran manejadores en el gestor y en la sesión
//! actual; ningún hilo hace sondeo. Spotify, el navegador y VLC publican su
//! estado en SMTC, así que una sola integración los cubre.

use std::sync::Mutex;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use isla_core::IslandEvent;
use tauri::Emitter;
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{DataReader, IRandomAccessStreamReference},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
};

/// Diferencia entre la época de Windows (1601) y la de Unix, en unidades de 100 ns.
const FILETIME_UNIX_OFFSET: i64 = 116_444_736_000_000_000;
/// Tope de carátula (bytes): evita enviar imágenes enormes a la interfaz.
const MAX_ARTWORK_BYTES: u32 = 2 * 1024 * 1024;

struct Active {
    session: Session,
    tokens: [i64; 3],
}

static ACTIVE: Mutex<Vec<Active>> = Mutex::new(Vec::new());
/// Aplicaciones con tarjeta publicada (para retirar las que desaparecen).
static PUBLISHED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Último estado enviado por aplicación: (app, clave, posición, instante).
static LAST_SENT: Mutex<Vec<(String, String, u64, std::time::Instant)>> = Mutex::new(Vec::new());
/// Clave de la última carátula enviada por aplicación.
static LAST_ART: Mutex<Vec<(String, String, Option<u64>)>> = Mutex::new(Vec::new());

/// Última carátula enviada por aplicación: la interfaz puede cargarse después
/// del evento y la pide con `get_artworks`.
static ART_DATA: Mutex<Vec<(String, Option<String>)>> = Mutex::new(Vec::new());

pub fn artworks() -> std::collections::HashMap<String, Option<String>> {
    ART_DATA
        .lock()
        .map(|v| v.iter().cloned().collect())
        .unwrap_or_default()
}

fn remember_art(app: &str, art: &Option<String>) {
    if let Ok(mut v) = ART_DATA.lock() {
        v.retain(|(a, _)| a != app);
        v.push((app.to_owned(), art.clone()));
    }
}

#[derive(serde::Serialize, Clone)]
struct Artwork {
    app: String,
    art: Option<String>,
}

pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        if let Err(e) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
            eprintln!("[media] RoInitialize: {e}");
        }
        let manager = match Manager::RequestAsync().and_then(|op| op.join()) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("[media] RequestAsync: {e}");
                return;
            }
        };
        attach(&app, &manager);
        let for_manager = app.clone();
        let handler = TypedEventHandler::new(move |sender: windows::core::Ref<Manager>, _| {
            if let Some(manager) = sender.as_ref() {
                attach(&for_manager, manager);
            }
            Ok(())
        });
        if manager.CurrentSessionChanged(&handler).is_err() {
            return;
        }
        // Spotify, el navegador y VLC pueden ser sesiones distintas a la «actual».
        let for_sessions = app.clone();
        let sessions_handler =
            TypedEventHandler::new(move |sender: windows::core::Ref<Manager>, _| {
                if let Some(manager) = sender.as_ref() {
                    attach(&for_sessions, manager);
                }
                Ok(())
            });
        let _ = manager.SessionsChanged(&sessions_handler);
        // El gestor debe seguir vivo mientras la aplicación esté abierta.
        loop {
            std::thread::park();
        }
    });
}

/// Se engancha a todas las sesiones del gestor (o limpia la tarjeta si no hay).
fn attach(app: &tauri::AppHandle, manager: &Manager) {
    detach();
    let sessions: Vec<Session> = manager
        .GetSessions()
        .map(|list| list.into_iter().collect())
        .unwrap_or_default();
    if sessions.is_empty() {
        retire(app);
        return;
    }
    let mut active = Vec::new();
    for session in sessions {
        let register = |kind: u8| -> Option<i64> {
            let app = app.clone();
            match kind {
                0 => session
                    .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                        refresh(&app, true);
                        Ok(())
                    }))
                    .ok(),
                1 => session
                    .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                        refresh(&app, true);
                        Ok(())
                    }))
                    .ok(),
                _ => session
                    .TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                        refresh(&app, false);
                        Ok(())
                    }))
                    .ok(),
            }
        };
        if let (Some(a), Some(b), Some(c)) = (register(0), register(1), register(2)) {
            active.push(Active {
                session: session.clone(),
                tokens: [a, b, c],
            });
        }
    }
    if let Ok(mut slot) = ACTIVE.lock() {
        *slot = active;
    }
    refresh(app, true);
}

fn detach() {
    let Ok(mut active) = ACTIVE.lock() else {
        return;
    };
    for old in active.drain(..) {
        let _ = old.session.RemoveMediaPropertiesChanged(old.tokens[0]);
        let _ = old.session.RemovePlaybackInfoChanged(old.tokens[1]);
        let _ = old.session.RemoveTimelinePropertiesChanged(old.tokens[2]);
    }
}

fn retire(app: &tauri::AppHandle) {
    let gone: Vec<String> = PUBLISHED
        .lock()
        .map(|mut p| p.drain(..).collect())
        .unwrap_or_default();
    for id in gone {
        crate::ingest(app, IslandEvent::Dismiss { id });
    }
    if let Ok(mut v) = LAST_ART.lock() {
        v.clear();
    }
    if let Ok(mut v) = LAST_SENT.lock() {
        v.clear();
    }
}

fn sessions() -> Vec<Session> {
    ACTIVE
        .lock()
        .map(|a| a.iter().map(|a| a.session.clone()).collect())
        .unwrap_or_default()
}

fn app_of(session: &Session) -> String {
    pretty_app(
        &session
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default(),
    )
}

fn ticks_to_ms(span: TimeSpan) -> u64 {
    (span.duration.max(0) / 10_000) as u64
}

/// Publica todas las sesiones y retira las aplicaciones que ya no existen.
fn refresh(app: &tauri::AppHandle, with_artwork: bool) {
    let mut seen = Vec::new();
    for session in sessions() {
        if let Some(name) = publish_session(app, &session, with_artwork) {
            seen.push(name);
        }
    }
    let gone: Vec<String> = PUBLISHED
        .lock()
        .map(|mut p| {
            let gone = p.iter().filter(|a| !seen.contains(a)).cloned().collect();
            *p = seen;
            gone
        })
        .unwrap_or_default();
    for id in gone {
        crate::ingest(app, IslandEvent::Dismiss { id });
    }
}

/// Emite el evento `Media` de una sesión y, si cambió, su carátula.
fn publish_session(
    app: &tauri::AppHandle,
    session: &Session,
    with_artwork: bool,
) -> Option<String> {
    let props = match session
        .TryGetMediaPropertiesAsync()
        .and_then(|op| op.join())
    {
        Ok(p) => p,
        Err(_) => return None,
    };
    let title = props
        .Title()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let artist = props
        .Artist()
        .map(|s| s.to_string_lossy())
        .ok()
        .filter(|s| !s.is_empty());
    let app_name = app_of(session);
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == Status::Playing);
    let (position_ms, duration_ms) = match session.GetTimelineProperties() {
        Ok(t) => {
            let start = t.StartTime().map(ticks_to_ms).unwrap_or(0);
            let end = t.EndTime().map(ticks_to_ms).unwrap_or(0);
            let pos = t.Position().map(ticks_to_ms).unwrap_or(0);
            let mut pos = pos.saturating_sub(start);
            // La posición es la de `LastUpdatedTime`: se avanza si está sonando.
            if playing && let Ok(updated) = t.LastUpdatedTime() {
                pos = pos.saturating_add(elapsed_since_ms(updated.universal_time));
            }
            let duration = end.saturating_sub(start);
            (if duration > 0 { pos.min(duration) } else { pos }, duration)
        }
        Err(_) => (0, 0),
    };
    if title.is_empty() && artist.is_none() {
        return None;
    }
    // SMTC repite eventos idénticos: solo se reenvía si algo cambió de verdad
    // o si la posición se desvía de lo que la interfaz ya extrapola.
    let key = format!("{title}\u{1f}{artist:?}\u{1f}{playing}\u{1f}{duration_ms}");
    let now = std::time::Instant::now();
    if let Ok(mut last) = LAST_SENT.lock() {
        if let Some(entry) = last.iter_mut().find(|e| e.0 == app_name) {
            if entry.1 == key {
                let expected = if playing {
                    entry
                        .2
                        .saturating_add(now.duration_since(entry.3).as_millis() as u64)
                } else {
                    entry.2
                };
                if expected.abs_diff(position_ms) < 1_500 {
                    // La carátula puede llegar después del título: se reintenta.
                    if with_artwork {
                        sync_artwork(
                            app,
                            session,
                            &props,
                            &app_name,
                            &title,
                            artist.as_deref(),
                            false,
                        );
                    }
                    return Some(app_name);
                }
            }
            *entry = (app_name.clone(), key, position_ms, now);
        } else {
            last.push((app_name.clone(), key, position_ms, now));
        }
    }
    crate::ingest(
        app,
        IslandEvent::Media {
            app: app_name.clone(),
            title: title.clone(),
            artist: artist.clone(),
            playing,
            position_ms,
            duration_ms,
        },
    );
    if with_artwork {
        sync_artwork(
            app,
            session,
            &props,
            &app_name,
            &title,
            artist.as_deref(),
            false,
        );
    }
    Some(app_name)
}

fn hash_art(art: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    art.hash(&mut h);
    h.finish()
}

/// Envía la carátula si cambió. Los navegadores publican el título antes que
/// la imagen (y a veces dejan la del vídeo anterior), así que al cambiar de
/// tema se vuelve a comprobar una vez pasado un instante.
fn sync_artwork(
    app: &tauri::AppHandle,
    session: &Session,
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
    app_name: &str,
    title: &str,
    artist: Option<&str>,
    force: bool,
) {
    let key = format!("{title}\u{1f}{}", artist.unwrap_or_default());
    let previous = LAST_ART
        .lock()
        .ok()
        .and_then(|v| v.iter().find(|(a, _, _)| a == app_name).cloned());
    let same_track = previous.as_ref().is_some_and(|(_, k, _)| *k == key);
    let has_art = previous.as_ref().is_some_and(|(_, _, h)| h.is_some());
    if same_track && has_art && !force {
        return;
    }
    let thumb = props.Thumbnail();
    let art = thumb.ok().and_then(|t| read_artwork(&t));
    let hash = art.as_deref().map(hash_art);
    if let Ok(mut v) = LAST_ART.lock() {
        v.retain(|(a, _, _)| a != app_name);
        v.push((app_name.to_owned(), key, hash));
    }
    let unchanged = previous.as_ref().is_some_and(|(_, _, h)| *h == hash) && same_track;
    if !unchanged && !(previous.as_ref().is_some_and(|(_, _, h)| *h == hash)) {
        remember_art(app_name, &art);
        let _ = app.emit(
            "island://artwork",
            Artwork {
                app: app_name.to_owned(),
                art,
            },
        );
    } else if !same_track && hash.is_none() {
        remember_art(app_name, &None);
        let _ = app.emit(
            "island://artwork",
            Artwork {
                app: app_name.to_owned(),
                art: None,
            },
        );
    }
    if !same_track && !force {
        let (app, session, name) = (app.clone(), session.clone(), app_name.to_owned());
        let expect = format!("{title}\u{1f}{}", artist.unwrap_or_default());
        std::thread::spawn(move || {
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            for wait_ms in [900u64, 2_500] {
                std::thread::sleep(std::time::Duration::from_millis(wait_ms));
                let Ok(props) = session
                    .TryGetMediaPropertiesAsync()
                    .and_then(|op| op.join())
                else {
                    return;
                };
                let t = props
                    .Title()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default();
                let a = props
                    .Artist()
                    .map(|s| s.to_string_lossy())
                    .ok()
                    .filter(|s| !s.is_empty());
                if format!("{t}\u{1f}{}", a.clone().unwrap_or_default()) != expect {
                    return;
                }
                sync_artwork(&app, &session, &props, &name, &t, a.as_deref(), true);
            }
        });
    }
}

fn elapsed_since_ms(updated_filetime: i64) -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as i64)
        .unwrap_or(0)
        + FILETIME_UNIX_OFFSET;
    (now.saturating_sub(updated_filetime).max(0) / 10_000) as u64
}

/// Convierte la carátula en una URL `data:` lista para un `<img>`.
fn read_artwork(reference: &IRandomAccessStreamReference) -> Option<String> {
    let stream = match reference.OpenReadAsync().and_then(|op| op.join()) {
        Ok(s) => s,
        Err(e) => {
            let _ = e;
            return None;
        }
    };
    let size = stream.Size().ok().and_then(|s| u32::try_from(s).ok())?;
    if size == 0 || size > MAX_ARTWORK_BYTES {
        return None;
    }
    let mime = stream
        .ContentType()
        .map(|s| s.to_string_lossy())
        .ok()
        .filter(|m| m.starts_with("image/"))
        .unwrap_or_else(|| "image/jpeg".into());
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// `Spotify.exe` → `Spotify`; `Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic` → `ZuneMusic`.
pub(crate) fn pretty_app(id: &str) -> String {
    let lower = id.to_lowercase();
    for (needle, name) in [
        ("spotify", "Spotify"),
        ("opera", "Opera"),
        ("msedge", "Edge"),
        ("edge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
        ("vlc", "VLC"),
    ] {
        if lower.contains(needle) {
            return name.to_owned();
        }
    }
    // Identificadores de paquete: se descartan los tramos que parecen un hash o un número.
    let usable = |t: &&str| {
        let t = t.trim_end_matches("_8wekyb3d8bbwe");
        !t.is_empty()
            && t.len() <= 24
            && t.chars().any(|c| c.is_alphabetic())
            && !t
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c.is_ascii_digit())
    };
    let tail = id.strip_suffix(".exe").unwrap_or(id);
    tail.split(['!', '.', '_'])
        .rev()
        .find(usable)
        .map_or_else(|| "Multimedia".to_owned(), str::to_owned)
}

/// Acciones de transporte desde la isla. `seek_ms` solo se usa con `seek`.
pub fn control(action: &str, seek_ms: Option<u64>, app: Option<&str>) -> Result<(), String> {
    let session = sessions()
        .into_iter()
        .find(|s| app.is_none_or(|name| app_of(s) == name))
        .ok_or("No hay ninguna sesión multimedia activa")?;
    let action = action.to_owned();
    std::thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let _ = match action.as_str() {
            "play_pause" => session.TryTogglePlayPauseAsync().and_then(|o| o.join()),
            "next" => session.TrySkipNextAsync().and_then(|o| o.join()),
            "previous" => session.TrySkipPreviousAsync().and_then(|o| o.join()),
            "seek" => {
                let ticks = seek_ms.unwrap_or(0).saturating_mul(10_000) as i64;
                session
                    .TryChangePlaybackPositionAsync(ticks)
                    .and_then(|o| o.join())
            }
            _ => Ok(false),
        };
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pretty_app;

    #[test]
    fn prettifies_app_ids() {
        assert_eq!(pretty_app("Spotify.exe"), "Spotify");
        assert_eq!(
            pretty_app("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "ZuneMusic"
        );
        assert_eq!(pretty_app(""), "Multimedia");
        assert_eq!(pretty_app("OperaSoftware.OperaStable.4A7F90"), "Opera");
        assert_eq!(
            pretty_app("Microsoft.ZuneVideo_8wekyb3d8bbwe!Microsoft.ZuneVideo"),
            "ZuneVideo"
        );
    }
}
