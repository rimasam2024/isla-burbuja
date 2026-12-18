//! Multimedia por MPRIS (D-Bus de sesión): señales `PropertiesChanged` de cualquier reproductor.
use futures_util::StreamExt;
use isla_core::IslandEvent;
use std::collections::HashMap;
use tauri::AppHandle;
use zbus::{
    Connection, MatchRule, MessageStream, message::Type, names::BusName, proxy,
    OwnedVariant,
};

const PREFIX: &str = "org.mpris.MediaPlayer2.";

#[proxy(
    interface = "org.mpris.MediaPlayer2",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait Root {
    #[zbus(property)]
    fn identity(&self) -> zbus::Result<String>;
}

#[proxy(
    interface = "org.mpris.MediaPlayer2.Player",
    default_path = "/org/mpris/MediaPlayer2"
)]
trait Player {
    #[zbus(property)]
    fn playback_status(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn metadata(&self) -> zbus::Result<HashMap<String, OwnedVariant>>;
    // La posición no emite señal de cambio: se lee siempre en el momento.
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> zbus::Result<i64>;
    fn play_pause(&self) -> zbus::Result<()>;
    fn next(&self) -> zbus::Result<()>;
    fn previous(&self) -> zbus::Result<()>;
    fn seek(&self, offset: i64) -> zbus::Result<()>;
}

pub(super) async fn run(app: &AppHandle) {
    if let Err(error) = watch(app).await {
        eprintln!("Multimedia (MPRIS) no disponible: {error}");
    }
}

async fn watch(app: &AppHandle) -> zbus::Result<()> {
    let connection = Connection::session().await?;
    // Se escucha antes de listar para no perder cambios entre ambos pasos.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface("org.freedesktop.DBus.Properties")
        .member("PropertiesChanged")
        .path("/org/mpris/MediaPlayer2")
        .build()?;
    let mut signals = MessageStream::for_match_rule(rule, &connection, None).await?;
    for name in players(&connection).await {
        publish(app, &connection, name.as_str()).await;
    }
    while let Some(message) = signals.next().await {
        let Ok(message) = message else { continue };
        if let Some(sender) = message.header().sender() {
            publish(app, &connection, sender.as_str()).await;
        }
    }
    Ok(())
}

async fn players(connection: &Connection) -> Vec<String> {
    let Ok(dbus) = zbus::fdo::DBusProxy::new(connection).await else {
        return Vec::new();
    };
    dbus.list_names()
        .await
        .map(|names| {
            names
                .into_iter()
                .map(|name| name.to_string())
                .filter(|name| name.starts_with(PREFIX))
                .collect()
        })
        .unwrap_or_default()
}

async fn player(connection: &Connection, name: &str) -> zbus::Result<PlayerProxy<'static>> {
    PlayerProxy::builder(connection)
        .destination(BusName::try_from(name.to_owned())?)
        .build()
        .await
}

async fn publish(app: &AppHandle, connection: &Connection, name: &str) {
    // Las señales de otros objetos con la misma ruta (no reproductores) fallan aquí y se ignoran.
    let Ok(proxy) = player(connection, name).await else {
        return;
    };
    let Ok(metadata) = proxy.metadata().await else {
        return;
    };
    let playing = proxy
        .playback_status()
        .await
        .is_ok_and(|status| status == "Playing");
    let title = text(&metadata, "xesam:title").unwrap_or_else(|| "Reproducción actualizada".into());
    let artist = metadata
        .get("xesam:artist")
        .and_then(|value| Vec::<String>::try_from(value.try_clone().ok()?).ok())
        .map(|artists| artists.join(", "))
        .filter(|artists| !artists.is_empty());
    let duration_ms = metadata
        .get("mpris:length")
        .and_then(micros)
        .map_or(0, |value| value / 1000);
    let position_ms = proxy
        .position()
        .await
        .map_or(0, |value| (value.max(0) / 1000) as u64);
    let identity = identity(connection, name).await;
    crate::ingest(
        app,
        IslandEvent::Media {
            app: identity,
            title,
            artist,
            playing,
            position_ms,
            duration_ms,
        },
    );
}

fn text(metadata: &HashMap<String, OwnedVariant>, key: &str) -> Option<String> {
    let value = metadata.get(key)?.try_clone().ok()?;
    String::try_from(value).ok().filter(|text| !text.is_empty())
}

/// `mpris:length` es `x` (µs) en la especificación, pero algunos reproductores envían `t`.
fn micros(value: &OwnedVariant) -> Option<u64> {
    let value = value.try_clone().ok()?;
    i64::try_from(value.try_clone().ok()?)
        .ok()
        .map(|number| number.max(0) as u64)
        .or_else(|| u64::try_from(value).ok())
}

async fn identity(connection: &Connection, name: &str) -> String {
    let fallback = name.strip_prefix(PREFIX).unwrap_or(name).to_owned();
    let Ok(destination) = BusName::try_from(name.to_owned()) else {
        return fallback;
    };
    let Ok(root) = RootProxy::builder(connection)
        .destination(destination)
        .build()
        .await
    else {
        return fallback;
    };
    root.identity().await.unwrap_or(fallback)
}

/// Controles de transporte (`play_pause`, `next`, `previous`, `seek`) sobre el reproductor
/// indicado por su nombre visible (`app`), o sobre el que esté sonando si no se indica.
pub fn control(action: &str, position_ms: Option<u64>, app: Option<&str>) -> Result<(), String> {
    zbus::block_on(async {
        let connection = Connection::session()
            .await
            .map_err(|error| error.to_string())?;
        let mut chosen = None;
        for name in players(&connection).await {
            let Ok(proxy) = player(&connection, &name).await else {
                continue;
            };
            let named = match app {
                Some(wanted) => identity(&connection, &name).await == wanted,
                None => proxy
                    .playback_status()
                    .await
                    .is_ok_and(|status| status == "Playing"),
            };
            if named {
                chosen = Some(proxy);
                break;
            }
            chosen.get_or_insert(proxy);
        }
        let proxy = chosen.ok_or("No hay ningún reproductor compatible con MPRIS")?;
        let result = match action {
            "play_pause" => proxy.play_pause().await,
            "next" => proxy.next().await,
            "previous" => proxy.previous().await,
            "seek" => {
                let target = position_ms.ok_or("Falta la posición")? as i64 * 1000;
                let current = proxy.position().await.unwrap_or(0);
                proxy.seek(target - current).await
            }
            other => return Err(format!("Acción multimedia desconocida: {other}")),
        };
        result.map_err(|error| error.to_string())
    })
}
