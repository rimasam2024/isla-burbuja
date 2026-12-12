use crate::ingest;
use isla_core::{IslandEvent, SystemKind};
use std::{collections::HashSet, thread};
use tauri::AppHandle;
use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET,
            REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_FILTER, REG_QWORD, RegCloseKey, RegEnumKeyW,
            RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW,
        },
    },
    core::PCWSTR,
};

const CAPABILITY_ROOT: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\";

fn is_active(start: Option<u64>, stop: Option<u64>) -> bool {
    matches!((start, stop), (Some(start), Some(stop)) if start > stop)
}

fn parse_qword(value_type: u32, bytes: &[u8]) -> Option<u64> {
    if value_type != REG_QWORD.0 || bytes.len() != 8 {
        return None;
    }
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

fn app_label(key_name: &str) -> String {
    key_name
        .rsplit(['#', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(key_name)
        .to_string()
}

fn open_key(
    parent: HKEY,
    path: &str,
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
) -> Option<HKEY> {
    let path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut key = HKEY::default();
    let status = unsafe { RegOpenKeyExW(parent, PCWSTR(path.as_ptr()), None, access, &mut key) };
    (status == ERROR_SUCCESS).then_some(key)
}

fn read_qword(key: HKEY, value_name: &str) -> Option<u64> {
    let name: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
    let mut value_type = REG_QWORD;
    let mut bytes = [0u8; 8];
    let mut size = bytes.len() as u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut value_type),
            Some(bytes.as_mut_ptr()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS)
        .then(|| parse_qword(value_type.0, &bytes[..size as usize]))
        .flatten()
}

fn list_active_apps(root: HKEY) -> HashSet<String> {
    let mut active = HashSet::new();
    let mut index = 0;
    loop {
        let mut name = [0u16; 512];
        let status = unsafe { RegEnumKeyW(root, index, Some(&mut name)) };
        if status != ERROR_SUCCESS {
            break;
        }
        // RegEnumKeyW does not return the written length, so the terminating NUL
        // identifies the subkey name in the zero-initialized buffer.
        let length = name
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(name.len());
        let key_name = String::from_utf16_lossy(&name[..length]);
        if let Some(app_key) = open_key(root, &key_name, KEY_READ) {
            let started = read_qword(app_key, "LastUsedTimeStart");
            let stopped = read_qword(app_key, "LastUsedTimeStop");
            if is_active(started, stopped) {
                active.insert(app_label(&key_name));
            }
            unsafe {
                let _ = RegCloseKey(app_key);
            }
        }
        index += 1;
    }
    active
}

fn watch_capability(app: AppHandle, capability: &'static str, kind: SystemKind) {
    thread::spawn(move || {
        let path = format!("{CAPABILITY_ROOT}{capability}\\NonPackaged");
        let Some(root) = open_key(HKEY_CURRENT_USER, &path, KEY_READ | KEY_NOTIFY) else {
            return;
        };
        let mut previous = HashSet::new();
        let filter = REG_NOTIFY_FILTER(REG_NOTIFY_CHANGE_NAME.0 | REG_NOTIFY_CHANGE_LAST_SET.0);
        loop {
            let current = list_active_apps(root);
            for label in current.difference(&previous) {
                ingest(
                    &app,
                    IslandEvent::System {
                        kind,
                        on: true,
                        value: None,
                        label: Some(label.clone()),
                    },
                );
            }
            for label in previous.difference(&current) {
                ingest(
                    &app,
                    IslandEvent::System {
                        kind,
                        on: false,
                        value: None,
                        label: Some(label.clone()),
                    },
                );
            }
            previous = current;

            let status = unsafe { RegNotifyChangeKeyValue(root, true, filter, None, false) };
            if status != ERROR_SUCCESS {
                break;
            }
        }
        unsafe {
            let _ = RegCloseKey(root);
        }
    });
}

pub fn start(app: AppHandle) {
    watch_capability(app.clone(), "microphone", SystemKind::Microphone);
    watch_capability(app, "webcam", SystemKind::Camera);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_state_requires_start_newer_than_stop() {
        assert!(is_active(Some(20), Some(10)));
        assert!(!is_active(Some(10), Some(10)));
        assert!(!is_active(Some(9), Some(10)));
        assert!(!is_active(Some(20), None));
        assert!(!is_active(None, Some(10)));
    }

    #[test]
    fn qword_parser_checks_registry_type_and_size() {
        assert_eq!(parse_qword(REG_QWORD.0, &42u64.to_le_bytes()), Some(42));
        assert_eq!(parse_qword(REG_QWORD.0, &[1, 2]), None);
        assert_eq!(parse_qword(4, &42u64.to_le_bytes()), None);
    }

    #[test]
    fn executable_label_uses_last_path_component() {
        assert_eq!(app_label("C:#Apps#player.exe"), "player.exe");
        assert_eq!(app_label("C:\\Apps\\camera.exe"), "camera.exe");
    }
}
