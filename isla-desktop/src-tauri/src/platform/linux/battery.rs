//! Batería por UPower (`DisplayDevice`): se reacciona a cambios de propiedades.
use futures_util::StreamExt;
use isla_core::{IslandEvent, SystemKind};
use tauri::AppHandle;
use zbus::{Connection, proxy};

#[proxy(
    interface = "org.freedesktop.UPower.Device",
    default_service = "org.freedesktop.UPower",
    default_path = "/org/freedesktop/UPower/devices/DisplayDevice"
)]
trait Device {
    #[zbus(property)]
    fn percentage(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn is_present(&self) -> zbus::Result<bool>;
}

pub(super) async fn run(app: &AppHandle) {
    if let Err(error) = watch(app).await {
        eprintln!("Batería (UPower) no disponible: {error}");
    }
}

async fn watch(app: &AppHandle) -> zbus::Result<()> {
    let connection = Connection::system().await?;
    let device = DeviceProxy::new(&connection).await?;
    publish(app, &device).await;
    let percentage = device.receive_percentage_changed().await.map(|_| ());
    let state = device.receive_state_changed().await.map(|_| ());
    let present = device.receive_is_present_changed().await.map(|_| ());
    let mut changes = futures_util::stream::select(
        futures_util::stream::select(percentage, state),
        present,
    );
    while changes.next().await.is_some() {
        publish(app, &device).await;
    }
    Ok(())
}

async fn publish(app: &AppHandle, device: &DeviceProxy<'_>) {
    let present = device.is_present().await.unwrap_or(false);
    let percent = if present {
        device.percentage().await.ok().map(|value| value as f32)
    } else {
        None
    };
    // Estados de UPower: 1 cargando, 4 completa, 5 pendiente de carga.
    let charging = present && matches!(device.state().await, Ok(1 | 4 | 5));
    crate::ingest(
        app,
        IslandEvent::System {
            kind: SystemKind::Battery,
            on: percent.is_some(),
            value: percent,
            label: None,
        },
    );
    crate::ingest(
        app,
        IslandEvent::System {
            kind: SystemKind::Charging,
            on: charging,
            value: None,
            label: None,
        },
    );
}
