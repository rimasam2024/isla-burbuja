use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use isla_core::IslandEvent;
use notify::{Event, EventKind, RecursiveMode, Watcher};

#[derive(Debug, PartialEq, Eq)]
struct TemporaryDownload {
    id: String,
    label: String,
}

fn classify_temporary_name(name: &str) -> Option<TemporaryDownload> {
    let path = Path::new(name);
    let extension = path.extension()?.to_str()?;
    let lower = extension.to_ascii_lowercase();
    if !matches!(lower.as_str(), "crdownload" | "part" | "tmp") {
        return None;
    }

    let id = name.to_owned();
    let label = path.file_stem()?.to_str()?.to_owned();
    Some(TemporaryDownload { id, label })
}

fn emit(app: &tauri::AppHandle, id: String, label: String, fraction: f32, done: bool) {
    crate::ingest(
        app,
        IslandEvent::Progress {
            id,
            label,
            fraction,
            done,
        },
    );
}

fn handle_event(app: &tauri::AppHandle, event: Event, active: &mut HashSet<PathBuf>) {
    let removed = matches!(event.kind, EventKind::Remove(_));
    for path in event.paths {
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        let Some(download) = classify_temporary_name(name) else {
            continue;
        };

        if removed || (active.contains(&path) && !path.exists()) {
            if active.remove(&path) {
                let mut final_path = path.clone();
                final_path.set_file_name(&download.label);
                if final_path.is_file() {
                    emit(app, download.id, download.label, 1.0, true);
                }
            }
        } else if active.insert(path) {
            emit(app, download.id, download.label, 0.0, false);
        }
    }
}

pub fn start(app: tauri::AppHandle) {
    thread::spawn(move || {
        let Some(user_profile) = std::env::var_os("USERPROFILE") else {
            return;
        };
        let downloads = PathBuf::from(user_profile).join("Downloads");
        if !downloads.is_dir() {
            return;
        }

        let (sender, receiver) = mpsc::channel::<notify::Result<Event>>();
        let Ok(mut watcher) = notify::recommended_watcher(move |event| {
            let _ = sender.send(event);
        }) else {
            return;
        };
        if watcher
            .watch(&downloads, RecursiveMode::NonRecursive)
            .is_err()
        {
            return;
        }

        let mut active = HashSet::new();
        while let Ok(event) = receiver.recv() {
            if let Ok(event) = event {
                handle_event(&app, event, &mut active);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{TemporaryDownload, classify_temporary_name};

    #[test]
    fn classifies_supported_temporary_download_names() {
        assert_eq!(
            classify_temporary_name("setup.exe.crdownload"),
            Some(TemporaryDownload {
                id: "setup.exe.crdownload".into(),
                label: "setup.exe".into(),
            })
        );
        assert_eq!(
            classify_temporary_name("archive.zip.part"),
            Some(TemporaryDownload {
                id: "archive.zip.part".into(),
                label: "archive.zip".into(),
            })
        );
        assert_eq!(
            classify_temporary_name("video.tmp"),
            Some(TemporaryDownload {
                id: "video.tmp".into(),
                label: "video".into(),
            })
        );
        assert_eq!(classify_temporary_name("notes.txt"), None);
    }

    #[test]
    fn temporary_extensions_are_case_insensitive() {
        assert_eq!(
            classify_temporary_name("setup.EXE.CRDOWNLOAD")
                .unwrap()
                .label,
            "setup.EXE"
        );
    }
}
