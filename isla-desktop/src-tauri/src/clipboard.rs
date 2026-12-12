//! Historial del portapapeles de texto.

use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipEntry {
    pub id: u64,
    pub text: String,
    pub pinned: bool,
    pub ts_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ClipboardHistory {
    entries: Vec<ClipEntry>,
    max: usize,
    next_id: u64,
}

impl ClipboardHistory {
    pub fn new(max: usize) -> Self {
        Self {
            entries: Vec::new(),
            max,
            next_id: 1,
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn push(&mut self, text: String, ts_ms: u64) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry.text == text) {
            let mut entry = self.entries.remove(index);
            let changed = index != 0 || entry.ts_ms != ts_ms;
            entry.ts_ms = ts_ms;
            self.entries.insert(0, entry);
            self.sort_entries();
            return changed;
        }

        let entry = ClipEntry {
            id: self.next_id,
            text,
            pinned: false,
            ts_ms,
        };
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.entries.push(entry);
        self.sort_entries();
        self.trim_to_max();
        true
    }

    pub fn entries(&self) -> &[ClipEntry] {
        &self.entries
    }

    pub fn toggle_pin(&mut self, id: u64) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.pinned = !entry.pinned;
            self.sort_entries();
            self.trim_to_max();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|entry| entry.id != id);
    }

    pub fn clear_unpinned(&mut self) {
        self.entries.retain(|entry| entry.pinned);
    }

    pub fn search(&self, query: &str) -> Vec<ClipEntry> {
        let query = query.to_lowercase();
        self.entries
            .iter()
            .filter(|entry| entry.text.to_lowercase().contains(&query))
            .cloned()
            .collect()
    }

    fn sort_entries(&mut self) {
        self.entries
            .sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.ts_ms.cmp(&a.ts_ms)));
    }

    fn trim_to_max(&mut self) {
        while self.entries.len() > self.max {
            if let Some(index) = self.entries.iter().rposition(|entry| !entry.pinned) {
                self.entries.remove(index);
            } else {
                break;
            }
        }
    }

    fn from_entries(max: usize, mut entries: Vec<ClipEntry>) -> Self {
        entries.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.ts_ms.cmp(&a.ts_ms)));
        let mut history = Self {
            entries,
            max,
            next_id: 1,
        };
        history.next_id = history
            .entries
            .iter()
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0)
            .wrapping_add(1)
            .max(1);
        history.trim_to_max();
        history
    }
}

#[derive(Serialize, Deserialize)]
struct SavedHistory {
    max: usize,
    entries: Vec<ClipEntry>,
}

pub fn load(path: &Path) -> ClipboardHistory {
    let parsed: io::Result<SavedHistory> =
        File::open(path).and_then(|file| serde_json::from_reader(file).map_err(io::Error::other));
    match parsed {
        Ok(saved) => ClipboardHistory::from_entries(saved.max, saved.entries),
        Err(_) => ClipboardHistory::new(100),
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn save(h: &ClipboardHistory, path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut temp_path = None;
    let mut temp_file = None;
    for _ in 0..100 {
        let suffix = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{file_name}.{}.{}.tmp",
            std::process::id(),
            suffix
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp_path = Some(candidate);
                temp_file = Some(file);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    let temp_path = temp_path.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "No se pudo crear el archivo temporal",
        )
    })?;
    let result = (|| {
        let mut file = temp_file.expect("el archivo temporal fue creado");
        serde_json::to_writer_pretty(
            &mut file,
            &SavedHistory {
                max: h.max,
                entries: h.entries.clone(),
            },
        )
        .map_err(io::Error::other)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        fs::rename(&temp_path, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

#[cfg(windows)]
pub fn read_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    unsafe {
        OpenClipboard(None).ok()?;
        let result = (|| {
            let handle = GetClipboardData(13).ok()?;
            let global = HGLOBAL(handle.0);
            let ptr = GlobalLock(global);
            if ptr.is_null() {
                return None;
            }
            let len = GlobalSize(global) / std::mem::size_of::<u16>();
            let units = std::slice::from_raw_parts(ptr.cast::<u16>(), len);
            let end = units
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(units.len());
            let text = String::from_utf16_lossy(&units[..end]);
            let _ = GlobalUnlock(global);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(windows)]
pub fn write_text(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let memory =
            GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).map_err(|error| error.to_string())?;
        let ptr = GlobalLock(memory);
        if ptr.is_null() {
            return Err("No se pudo bloquear la memoria del portapapeles".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
        let _ = GlobalUnlock(memory);
        if let Err(error) = OpenClipboard(None) {
            return Err(error.to_string());
        }
        let result = (|| {
            EmptyClipboard().map_err(|error| error.to_string())?;
            SetClipboardData(13, Some(HANDLE(memory.0))).map_err(|error| error.to_string())?;
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(windows)]
mod listener {
    use super::read_text;
    use std::cell::RefCell;
    use std::thread;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::AddClipboardFormatListener;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
        RegisterClassW, TranslateMessage, WM_CLIPBOARDUPDATE, WM_QUIT, WNDCLASSW,
    };
    use windows::core::w;

    type ChangeCallback = Box<dyn Fn(String)>;
    thread_local! { static CALLBACK: RefCell<Option<ChangeCallback>> = RefCell::new(None); }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_CLIPBOARDUPDATE {
            for attempt in 0..3 {
                if let Some(text) = read_text() {
                    CALLBACK.with(|callback| {
                        if let Some(callback) = callback.borrow().as_ref() {
                            callback(text);
                        }
                    });
                    break;
                }
                if attempt < 2 {
                    thread::sleep(std::time::Duration::from_millis(20));
                }
            }
            LRESULT(0)
        } else {
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
    }

    pub(super) fn listen(on_change: impl Fn(String) + Send + 'static) -> thread::JoinHandle<()> {
        thread::spawn(move || unsafe {
            CALLBACK.with(|callback| *callback.borrow_mut() = Some(Box::new(on_change)));
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                lpszClassName: w!("IslaClipboardListener"),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return;
            }
            let window = match CreateWindowExW(
                Default::default(),
                class.lpszClassName,
                w!(""),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            ) {
                Ok(window) => window,
                Err(_) => return,
            };
            if AddClipboardFormatListener(window).is_err() {
                return;
            }
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                if message.message == WM_QUIT {
                    break;
                }
                let _ = TranslateMessage(&message);
                let _ = DispatchMessageW(&message);
            }
        })
    }
}

#[cfg(windows)]
pub fn listen(on_change: impl Fn(String) + Send + 'static) -> std::thread::JoinHandle<()> {
    listener::listen(on_change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "isla-clipboard-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path.join(name)
    }

    #[test]
    fn push_deduplicates_pins_and_trims_oldest_unpinned() {
        let mut history = ClipboardHistory::new(2);
        assert!(history.push("uno".into(), 1));
        assert!(history.push("dos".into(), 2));
        assert!(history.push("uno".into(), 3));
        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[0].text, "uno");
        history.toggle_pin(history.entries()[1].id);
        assert!(history.push("tres".into(), 4));
        assert!(
            history
                .entries()
                .iter()
                .any(|entry| entry.pinned && entry.text == "dos")
        );
        assert!(!history.push("  \n".into(), 5));
    }

    #[test]
    fn clear_and_search_work() {
        let mut history = ClipboardHistory::new(10);
        history.push("Hola Mundo".into(), 1);
        let id = history.entries()[0].id;
        history.toggle_pin(id);
        history.push("otro".into(), 2);
        assert_eq!(history.search("MUNDO").len(), 1);
        history.clear_unpinned();
        assert_eq!(history.entries().len(), 1);
    }

    #[test]
    fn load_save_and_corrupt_file() {
        let path = temp_path("history.json");
        let mut history = ClipboardHistory::new(5);
        history.push("texto".into(), 42);
        save(&history, &path).unwrap();
        assert_eq!(load(&path).entries(), history.entries());
        fs::write(&path, "no es json").unwrap();
        assert!(load(&path).entries().is_empty());
    }
}
