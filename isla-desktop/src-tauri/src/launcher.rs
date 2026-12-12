//! Lanzador de programas y scripts de la isla.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LaunchEntry {
    pub id: String,
    pub name: String,
    pub target: String,
    pub args: Vec<String>,
    pub kind: LaunchKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchKind {
    Program,
    Script,
}

pub fn load(path: &Path) -> Vec<LaunchEntry> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, entries: &[LaunchEntry]) -> std::io::Result<()> {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let bytes = serde_json::to_vec_pretty(entries)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let (temporary, mut file) = loop {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{file_name}.{}.{}.tmp", std::process::id(), id));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    use std::io::Write;
    if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    drop(file);
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

pub fn search(entries: &[LaunchEntry], query: &str) -> Vec<LaunchEntry> {
    if query.trim().is_empty() {
        return entries.to_vec();
    }
    let query = normalize(query.trim());
    let mut ranked: Vec<(u8, usize, &LaunchEntry)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let name = normalize(&entry.name);
            let target = normalize(&entry.target);
            let rank = if name.starts_with(&query) || target.starts_with(&query) {
                Some(0)
            } else if name.contains(&query) || target.contains(&query) {
                Some(1)
            } else if is_subsequence(&query, &name) || is_subsequence(&query, &target) {
                Some(2)
            } else {
                None
            }?;
            Some((rank, index, entry))
        })
        .collect();
    ranked.sort_by_key(|(rank, index, _)| (*rank, *index));
    ranked
        .into_iter()
        .map(|(_, _, entry)| entry.clone())
        .collect()
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|character| match character {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' => Some('u'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            other if !is_combining_mark(other) => Some(other),
            _ => None,
        })
        .collect()
}

fn is_combining_mark(character: char) -> bool {
    matches!(character as u32, 0x0300..=0x036f)
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut remaining = haystack.chars();
    needle
        .chars()
        .all(|wanted| remaining.by_ref().any(|character| character == wanted))
}

pub fn launch(entry: &LaunchEntry) -> Result<(), String> {
    let target = entry.target.trim();
    if target.is_empty() {
        return Err("El destino está vacío".to_string());
    }
    if !Path::new(target).exists() {
        return Err(format!("No existe el destino: {target}"));
    }

    // Accesos directos, instaladores y documentos no son ejecutables (error 193): los abre el shell.
    #[cfg(windows)]
    if entry.kind == LaunchKind::Program && !is_executable(target) {
        use std::os::windows::process::CommandExt;
        return Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(target)
            .args(&entry.args)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("No se pudo abrir el destino: {error}"));
    }

    let mut command = if entry.kind == LaunchKind::Program {
        let mut command = Command::new(target);
        command.args(&entry.args);
        command
    } else {
        script_command(target, &entry.args)?
    };
    #[cfg(windows)]
    if entry.kind == LaunchKind::Script {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("No se pudo iniciar el destino: {error}"))
}

#[cfg(windows)]
fn is_executable(target: &str) -> bool {
    Path::new(target)
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("com"))
}

fn script_command(target: &str, args: &[String]) -> Result<Command, String> {
    let extension = Path::new(target)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut command = match extension.as_str() {
        "ps1" => {
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", target]);
            command
        }
        "bat" | "cmd" => {
            let mut command = Command::new("cmd");
            command.args(["/C", target]);
            command
        }
        "sh" => {
            let mut command = Command::new("sh");
            command.arg(target);
            command
        }
        "py" => {
            let mut command = Command::new("python");
            command.arg(target);
            command
        }
        _ => return Err("Extensión de script no compatible".to_string()),
    };
    command.args(args);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(label: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "isla-launcher-{label}-{}-{stamp}.json",
            std::process::id()
        ))
    }

    fn entry(name: &str) -> LaunchEntry {
        LaunchEntry {
            id: name.to_string(),
            name: name.to_string(),
            target: format!("{name}.exe"),
            args: Vec::new(),
            kind: LaunchKind::Program,
        }
    }

    #[test]
    fn search_prioriza_prefijo_subcadena_y_subsecuencia() {
        let entries = vec![
            entry("xxabc"),
            entry("abc inicio"),
            entry("xabcx"),
            entry("axbyc"),
        ];
        assert_eq!(
            search(&entries, "abc")
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["abc inicio", "xxabc", "xabcx", "axbyc"]
        );
        assert_eq!(
            search(&entries, "")
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            vec!["xxabc", "abc inicio", "xabcx", "axbyc"]
        );
        assert_eq!(search(&[entry("Árbol")], "arbol").len(), 1);
    }

    #[test]
    fn save_y_load_hacen_ida_y_vuelta() {
        let path = temp_path("roundtrip");
        let entries = vec![entry("Editor")];
        save(&path, &entries).unwrap();
        assert_eq!(load(&path), entries);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn load_devuelve_vacio_para_json_corrupto() {
        let path = temp_path("corrupt");
        fs::write(&path, b"{").unwrap();
        assert!(load(&path).is_empty());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn launch_rechaza_destino_inexistente() {
        let mut item = entry("Missing");
        item.target = std::env::temp_dir()
            .join("isla-target-que-no-existe")
            .display()
            .to_string();
        assert!(launch(&item).is_err());
    }
}
