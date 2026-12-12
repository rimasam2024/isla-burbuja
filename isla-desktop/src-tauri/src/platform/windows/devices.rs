use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use isla_core::{IslandEvent, SystemKind};
use windows::{
    Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher},
    Foundation::TypedEventHandler,
    core::{HSTRING, IInspectable},
};

const BLUETOOTH_AQS: &str = "(System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True OR System.Devices.Aep.IsConnected:=System.StructuredQueryType.Boolean#True) AND System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\"";
const USB_AQS: &str =
    "System.Devices.InterfaceClassGuid:=\"{A5DCBF10-6530-11D2-901F-00C04FB951ED}\"";

fn emit_device(app: &tauri::AppHandle, kind: SystemKind, on: bool, label: Option<String>) {
    crate::ingest(
        app,
        IslandEvent::System {
            kind,
            on,
            value: None,
            label,
        },
    );
}

fn watch(
    app: tauri::AppHandle,
    kind: SystemKind,
    aqs: &'static str,
) -> windows::core::Result<DeviceWatcher> {
    let watcher = DeviceInformation::CreateWatcherAqsFilter(&HSTRING::from(aqs))?;
    let enumerated = Arc::new(AtomicBool::new(false));
    let names = Arc::new(Mutex::new(HashMap::<String, String>::new()));

    let added_app = app.clone();
    let added_done = Arc::clone(&enumerated);
    let added_names = Arc::clone(&names);
    watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
        move |_, info| {
            let Ok(info) = info.ok() else { return Ok(()) };
            let id = info.Id().map(|id| id.to_string_lossy()).unwrap_or_default();
            let name = info.Name().ok().map(|name| name.to_string_lossy());
            if let (Ok(mut names), Some(name)) = (added_names.lock(), name.clone()) {
                names.insert(id, name.clone());
            }
            if added_done.load(Ordering::Acquire) {
                emit_device(&added_app, kind, true, name);
            }
            Ok(())
        },
    ))?;

    let removed_app = app.clone();
    let removed_done = Arc::clone(&enumerated);
    let removed_names = Arc::clone(&names);
    watcher.Removed(
        &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, update| {
            if removed_done.load(Ordering::Acquire) {
                let Ok(update) = update.ok() else {
                    return Ok(());
                };
                let Ok(id) = update.Id() else { return Ok(()) };
                let id = id.to_string_lossy();
                let label = removed_names
                    .lock()
                    .ok()
                    .and_then(|mut names| names.remove(&id));
                emit_device(&removed_app, kind, false, label);
            }
            Ok(())
        }),
    )?;

    let updated_app = app.clone();
    let updated_done = Arc::clone(&enumerated);
    let updated_names = Arc::clone(&names);
    watcher.Updated(
        &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, update| {
            if updated_done.load(Ordering::Acquire) {
                let Ok(update) = update.ok() else {
                    return Ok(());
                };
                let label = update.Id().ok().and_then(|id| {
                    updated_names
                        .lock()
                        .ok()
                        .and_then(|names| names.get(&id.to_string_lossy()).cloned())
                });
                emit_device(&updated_app, kind, true, label);
            }
            Ok(())
        }),
    )?;

    let completed = Arc::clone(&enumerated);
    watcher.EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
        move |_, _| {
            completed.store(true, Ordering::Release);
            Ok(())
        },
    ))?;
    watcher.Start()?;
    Ok(watcher)
}

pub fn start(app: tauri::AppHandle) {
    thread::spawn(move || {
        // Idempotente: si el hilo ya estaba inicializado, solo devuelve un aviso.
        let _ = unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )
        };
        let Ok(_bluetooth) = watch(app.clone(), SystemKind::Bluetooth, BLUETOOTH_AQS) else {
            return;
        };
        let Ok(_usb) = watch(app, SystemKind::Usb, USB_AQS) else {
            return;
        };
        loop {
            thread::park();
        }
    });
}
