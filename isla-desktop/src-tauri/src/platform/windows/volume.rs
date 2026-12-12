//! Volumen maestro del dispositivo de salida predeterminado (WASAPI).
use windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
        eRender,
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
