//! Altas y bajas USB por eventos del kernel (socket netlink `NETLINK_KOBJECT_UEVENT`).
//!
//! No usa `libudev`: el kernel envía cada alta y baja en el grupo 1 y el hilo duerme en `recv`
//! hasta que llega una, sin sondeo.
use isla_core::{IslandEvent, SystemKind};
use std::{fs, io, mem};
use tauri::AppHandle;

const NETLINK_KOBJECT_UEVENT: i32 = 15;
const KERNEL_GROUP: u32 = 1;

pub(super) fn run(app: &AppHandle) {
    if let Err(error) = watch(app) {
        eprintln!("USB (uevent) no disponible: {error}");
    }
}

fn watch(app: &AppHandle) -> io::Result<()> {
    let socket = open_socket()?;
    // Se abre el socket antes de contar para no perder altas entre ambos pasos.
    let mut devices = count_connected();
    emit(app, devices > 0);
    let mut buffer = vec![0u8; 8192];
    loop {
        let (length, sender) = receive(socket, &mut buffer)?;
        // Solo se confía en el kernel (pid 0): cualquier proceso puede escribir en otros grupos.
        if sender != 0 {
            continue;
        }
        let before = devices;
        match parse(&buffer[..length]) {
            Some(Change::Added) => devices += 1,
            Some(Change::Removed) => devices = devices.saturating_sub(1),
            None => {}
        }
        if devices != before {
            emit(app, devices > 0);
        }
    }
}

fn open_socket() -> io::Result<i32> {
    // SAFETY: llamadas directas a libc con argumentos válidos; el descriptor se cierra si falla.
    unsafe {
        let socket = libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
            NETLINK_KOBJECT_UEVENT,
        );
        if socket < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut address: libc::sockaddr_nl = mem::zeroed();
        address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
        address.nl_groups = KERNEL_GROUP;
        let bound = libc::bind(
            socket,
            (&raw const address).cast(),
            mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t,
        );
        if bound < 0 {
            let error = io::Error::last_os_error();
            libc::close(socket);
            return Err(error);
        }
        Ok(socket)
    }
}

/// Devuelve los bytes leídos y el `pid` del emisor (0 si es el kernel).
fn receive(socket: i32, buffer: &mut [u8]) -> io::Result<(usize, u32)> {
    // SAFETY: `buffer` y `address` son válidos durante la llamada y sus tamaños son los pasados.
    unsafe {
        let mut address: libc::sockaddr_nl = mem::zeroed();
        let mut address_length = mem::size_of::<libc::sockaddr_nl>() as libc::socklen_t;
        loop {
            let read = libc::recvfrom(
                socket,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                0,
                (&raw mut address).cast(),
                &mut address_length,
            );
            if read >= 0 {
                return Ok((read as usize, address.nl_pid));
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Change {
    Added,
    Removed,
}

/// Interpreta un uevent: `acción@ruta\0CLAVE=valor\0...`. Solo cuentan dispositivos USB
/// reales; se ignoran interfaces (`DEVTYPE=usb_interface`) y concentradores raíz (`usbN`).
fn parse(message: &[u8]) -> Option<Change> {
    let mut fields = message
        .split(|byte| *byte == 0)
        .filter_map(|field| std::str::from_utf8(field).ok());
    let header = fields.next()?;
    let (action, _) = header.split_once('@')?;
    let mut subsystem = None;
    let mut device_type = None;
    let mut path = None;
    for field in fields {
        match field.split_once('=') {
            Some(("SUBSYSTEM", value)) => subsystem = Some(value),
            Some(("DEVTYPE", value)) => device_type = Some(value),
            Some(("DEVPATH", value)) => path = Some(value),
            _ => {}
        }
    }
    if subsystem != Some("usb") || device_type != Some("usb_device") {
        return None;
    }
    if path?.rsplit('/').next()?.starts_with("usb") {
        return None;
    }
    match action {
        "add" => Some(Change::Added),
        "remove" => Some(Change::Removed),
        _ => None,
    }
}

/// Dispositivos presentes ahora: en `/sys/bus/usb/devices`, `1-1` es un dispositivo,
/// `1-1:1.0` una interfaz y `usb1` un concentrador raíz.
fn count_connected() -> usize {
    fs::read_dir("/sys/bus/usb/devices")
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    !name.contains(':') && !name.starts_with("usb")
                })
                .count()
        })
        .unwrap_or(0)
}

fn emit(app: &AppHandle, connected: bool) {
    crate::ingest(
        app,
        IslandEvent::System {
            kind: SystemKind::Usb,
            on: connected,
            value: None,
            label: Some("USB".into()),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(text: &str) -> Vec<u8> {
        text.replace('|', "\0").into_bytes()
    }

    #[test]
    fn counts_real_devices_only() {
        let added = event(
            "add@/devices/pci0000:00/usb1/1-1|ACTION=add|DEVPATH=/devices/pci0000:00/usb1/1-1|SUBSYSTEM=usb|DEVTYPE=usb_device|",
        );
        assert_eq!(parse(&added), Some(Change::Added));
        let removed = event(
            "remove@/devices/pci0000:00/usb1/1-1|DEVPATH=/devices/pci0000:00/usb1/1-1|SUBSYSTEM=usb|DEVTYPE=usb_device|",
        );
        assert_eq!(parse(&removed), Some(Change::Removed));
    }

    #[test]
    fn ignores_interfaces_hubs_and_other_subsystems() {
        let interface = event(
            "add@/x|DEVPATH=/devices/usb1/1-1/1-1:1.0|SUBSYSTEM=usb|DEVTYPE=usb_interface|",
        );
        assert_eq!(parse(&interface), None);
        let hub = event("add@/x|DEVPATH=/devices/pci0000:00/usb1|SUBSYSTEM=usb|DEVTYPE=usb_device|");
        assert_eq!(parse(&hub), None);
        let other = event("add@/x|DEVPATH=/devices/virtual/net/lo|SUBSYSTEM=net|");
        assert_eq!(parse(&other), None);
        let change = event("change@/x|DEVPATH=/devices/usb1/1-1|SUBSYSTEM=usb|DEVTYPE=usb_device|");
        assert_eq!(parse(&change), None);
    }
}
