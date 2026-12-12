//! Brillo del monitor principal mediante DDC/CI.

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromWindow};

struct PhysicalMonitors(Vec<PHYSICAL_MONITOR>);

impl Drop for PhysicalMonitors {
    fn drop(&mut self) {
        let _ = unsafe { DestroyPhysicalMonitors(&self.0) };
    }
}

fn primary_physical_monitors() -> Result<PhysicalMonitors, String> {
    let monitor = unsafe { MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY) };
    if monitor.0.is_null() {
        return Err("No se pudo localizar el monitor principal".into());
    }
    let mut count = 0;
    unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) }
        .map_err(|e| format!("DDC/CI no disponible para el monitor principal: {e}"))?;
    if count == 0 {
        return Err("El monitor principal no expone un monitor físico DDC/CI".into());
    }
    let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
    unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut monitors) }
        .map_err(|e| format!("No se pudieron abrir los monitores DDC/CI: {e}"))?;
    Ok(PhysicalMonitors(monitors))
}

fn monitor_brightness(handle: HANDLE) -> Result<(u32, u32, u32), String> {
    let (mut minimum, mut current, mut maximum) = (0, 0, 0);
    if unsafe { GetMonitorBrightness(handle, &mut minimum, &mut current, &mut maximum) } == 0 {
        return Err("El monitor no admite lectura de brillo por DDC/CI".into());
    }
    if maximum <= minimum {
        return Err("El monitor devolvió un rango de brillo DDC/CI inválido".into());
    }
    Ok((minimum, current, maximum))
}

fn normalize(value: u32, minimum: u32, maximum: u32) -> Option<f32> {
    (maximum > minimum).then(|| {
        (value.saturating_sub(minimum) as f32 / (maximum - minimum) as f32).clamp(0.0, 1.0)
    })
}

fn denormalize(level: f32, minimum: u32, maximum: u32) -> Option<u32> {
    (maximum > minimum).then(|| {
        (minimum as f64 + level.clamp(0.0, 1.0) as f64 * (maximum - minimum) as f64).round()
            as u32
    })
}

/// Lee el brillo normalizado del monitor principal (0.0..=1.0).
pub fn get() -> Option<f32> {
    let monitors = primary_physical_monitors().ok()?;
    let monitor = monitors.0.first()?;
    let (minimum, current, maximum) = monitor_brightness(monitor.hPhysicalMonitor).ok()?;
    normalize(current, minimum, maximum)
}

/// Ajusta el brillo DDC/CI del monitor principal, limitando `level` al rango 0.0..=1.0.
pub fn set(level: f32) -> Result<(), String> {
    let monitors = primary_physical_monitors()?;
    let monitor = monitors
        .0
        .first()
        .ok_or_else(|| "No se encontró el monitor físico principal".to_string())?;
    let (minimum, _, maximum) = monitor_brightness(monitor.hPhysicalMonitor)?;
    let brightness = denormalize(level, minimum, maximum)
        .ok_or_else(|| "El monitor devolvió un rango de brillo DDC/CI inválido".to_string())?;
    if unsafe { SetMonitorBrightness(monitor.hPhysicalMonitor, brightness) } == 0 {
        return Err("No se pudo establecer el brillo por DDC/CI".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{denormalize, normalize};

    #[test]
    fn scales_to_monitor_range() {
        assert_eq!(normalize(20, 20, 220), Some(0.0));
        assert_eq!(normalize(120, 20, 220), Some(0.5));
        assert_eq!(normalize(220, 20, 220), Some(1.0));
        assert_eq!(denormalize(-0.2, 20, 220), Some(20));
        assert_eq!(denormalize(0.5, 20, 220), Some(120));
        assert_eq!(denormalize(1.2, 20, 220), Some(220));
        assert_eq!(denormalize(0.5, 10, 10), None);
    }
}
