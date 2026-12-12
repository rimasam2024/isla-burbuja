//! Volumen maestro del dispositivo de salida predeterminado (WASAPI).
use windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    },
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

fn endpoint() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        // Puede devolver S_FALSE si el hilo ya estaba inicializado: es válido.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())
    }
}

/// Volumen entre 0.0 y 1.0.
pub fn get() -> Option<f32> {
    unsafe { endpoint().ok()?.GetMasterVolumeLevelScalar().ok() }
}

pub fn set(level: f32) -> Result<(), String> {
    let level = level.clamp(0.0, 1.0);
    unsafe {
        endpoint()?
            .SetMasterVolumeLevelScalar(level, std::ptr::null())
            .map_err(|e| e.to_string())
    }
}

/// Volumen de una aplicación con sesión de audio activa.
#[derive(serde::Serialize)]
pub struct AppVolume {
    pub pid: u32,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}

fn process_name(pid: u32) -> String {
    use windows::{
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        core::PWSTR,
    };
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return format!("PID {pid}");
        };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return format!("PID {pid}");
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
        file.strip_suffix(".exe").unwrap_or(file).to_string()
    }
}

/// Recorre las sesiones de audio del dispositivo predeterminado y aplica `f`
/// a cada una que no sea del sistema (pid 0).
fn for_each_session(
    mut f: impl FnMut(u32, &windows::Win32::Media::Audio::ISimpleAudioVolume) -> bool,
) -> Result<(), String> {
    use windows::{
        Win32::Media::Audio::{IAudioSessionControl2, IAudioSessionManager2, ISimpleAudioVolume},
        core::Interface,
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        let manager = device
            .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())?;
        let sessions = manager.GetSessionEnumerator().map_err(|e| e.to_string())?;
        let count = sessions.GetCount().map_err(|e| e.to_string())?;
        for i in 0..count {
            let Ok(control) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = control2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let Ok(simple) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            if f(pid, &simple) {
                break;
            }
        }
        Ok(())
    }
}

/// Aplicaciones con audio, ordenadas por nombre; una sola entrada por nombre.
pub fn list_apps() -> Vec<AppVolume> {
    let mut apps: Vec<AppVolume> = Vec::new();
    let _ = for_each_session(|pid, simple| {
        unsafe {
            let volume = simple.GetMasterVolume().unwrap_or(1.0);
            let muted = simple.GetMute().map(|m| m.as_bool()).unwrap_or(false);
            let name = process_name(pid);
            if !apps.iter().any(|a| a.name == name) {
                apps.push(AppVolume {
                    pid,
                    name,
                    volume,
                    muted,
                });
            }
        }
        false
    });
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Ajusta el volumen (0..=1) de todas las sesiones de la aplicación `name`.
pub fn set_app(name: &str, level: f32) -> Result<(), String> {
    let level = level.clamp(0.0, 1.0);
    let mut found = false;
    for_each_session(|pid, simple| {
        if process_name(pid) == name {
            found = true;
            let _ = unsafe { simple.SetMasterVolume(level, std::ptr::null()) };
        }
        false
    })?;
    if found {
        Ok(())
    } else {
        Err("La aplicación ya no tiene audio".into())
    }
}
