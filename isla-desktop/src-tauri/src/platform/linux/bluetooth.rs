//! Dispositivos Bluetooth por BlueZ (bus del sistema): conexiones y desconexiones por señal.
use futures_util::StreamExt;
use isla_core::{IslandEvent, SystemKind};
use std::collections::HashMap;
use tauri::AppHandle;
use zbus::{
    Connection, MatchRule, MessageStream, OwnedVariant, message::Type, proxy,
    proxy::CacheProperties,
};

#[proxy(interface = "org.bluez.Device1", default_service = "org.bluez")]
trait Device {
    #[zbus(property)]
    fn alias(&self) -> zbus::Result<String>;
}

pub(super) async fn run(app: &AppHandle) {
    if let Err(error) = watch(app).await {
        eprintln!("Bluetooth (BlueZ) no disponible: {error}");
    }
}

async fn watch(app: &AppHandle) -> zbus::Result<()> {
    let connection = Connection::system().await?;
    // Solo señales de `org.bluez` (un proceso cualquiera no puede hacerse pasar por BlueZ en el
    // bus del sistema) y solo de la interfaz de dispositivos.
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.bluez")
        .interface("org.freedesktop.DBus.Properties")
        .member("PropertiesChanged")
        .add_arg("org.bluez.Device1")
        .build()?;
    let mut signals = MessageStream::for_match_rule(rule, &connection, None).await?;
    while let Some(message) = signals.next().await {
        let Ok(message) = message else { continue };
        let Ok((_, changed, _)) =
            message
                .body()
                .deserialize::<(String, HashMap<String, OwnedVariant>, Vec<String>)>()
        else {
            continue;
        };
        let Some(connected) = changed
            .get("Connected")
            .and_then(|value| bool::try_from(value.try_clone().ok()?).ok())
        else {
            continue;
        };
        let label = match message.header().path() {
            Some(path) => alias(&connection, path.to_owned().into()).await,
            None => None,
        };
        crate::ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Bluetooth,
                on: connected,
                value: None,
                label,
            },
        );
    }
    Ok(())
}

async fn alias(connection: &Connection, path: zbus::OwnedObjectPath) -> Option<String> {
    DeviceProxy::builder(connection)
        .path(path)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?
        .alias()
        .await
        .ok()
}
