//! Volumen (PulseAudio/PipeWire) y brillo (backlight) de Linux, bajo demanda y sin sondeos.
//!
//! El volumen usa `pactl` (también lo ofrece `pipewire-pulse`) y, si no existe, `wpctl`
//! (WirePlumber). El brillo lee `/sys/class/backlight` y lo cambia a través de `logind`
//! (sin permisos especiales en una sesión activa) o, si no está, escribiendo en sysfs.
//! Solo cubre la pantalla integrada; los monitores externos (DDC con `ddcutil`) quedan fuera.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BACKLIGHT: &str = "/sys/class/backlight";

/// Ejecuta una orden con la configuración regional neutra (para leer su salida) y devuelve
/// la salida estándar si terminó bien.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Volumen de salida actual (0 a 1), o `None` si no hay servidor de audio.
pub fn volume() -> Option<f32> {
    run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])
        .and_then(|text| parse_pactl(&text))
        .or_else(|| {
            run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
                .and_then(|text| parse_wpctl(&text))
        })
}

/// Fija el volumen de salida (0 a 1).
pub fn set_volume(level: f32) -> Result<(), String> {
    let level = level.clamp(0.0, 1.0);
    let percent = format!("{}%", (level * 100.0).round() as u32);
    if run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &percent]).is_some() {
        return Ok(());
    }
    if run(
        "wpctl",
        &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{level:.2}")],
    )
    .is_some()
    {
        return Ok(());
    }
    Err("No hay servidor de audio (PulseAudio o PipeWire) que permita cambiar el volumen".into())
}

/// `Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / ...`:
/// se toma el primer canal.
fn parse_pactl(text: &str) -> Option<f32> {
    let percent = text.split('%').next()?.rsplit(|c: char| !c.is_ascii_digit()).next()?;
    percent
        .parse::<f32>()
        .ok()
        .map(|value| (value / 100.0).clamp(0.0, 1.0))
}

/// `Volume: 0.50` (con `[MUTED]` al final si está silenciado).
fn parse_wpctl(text: &str) -> Option<f32> {
    text.split_whitespace()
        .nth(1)?
        .parse::<f32>()
        .ok()
        .map(|value| value.clamp(0.0, 1.0))
}

/// Dispositivo de brillo preferido: `raw` (controla la luz directamente) antes que
/// `platform` y `firmware`, que suelen duplicar al primero.
fn pick_device(root: &Path) -> Option<PathBuf> {
    let rank = |path: &Path| match fs::read_to_string(path.join("type"))
        .unwrap_or_default()
        .trim()
    {
        "raw" => 0,
        "platform" => 1,
        _ => 2,
    };
    let mut devices: Vec<PathBuf> = fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    devices.sort_by_key(|path| (rank(path), path.clone()));
    devices.into_iter().next()
}

fn read_number(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_level(device: &Path) -> Option<f32> {
    let maximum = read_number(&device.join("max_brightness"))?;
    let current = read_number(&device.join("brightness"))?;
    (maximum > 0).then(|| (current as f32 / maximum as f32).clamp(0.0, 1.0))
}

/// Nivel crudo para `level`; nunca 0, porque muchos paneles quedan en negro y sin forma de
/// recuperarlos desde la propia pantalla.
fn raw_level(level: f32, maximum: u32) -> u32 {
    ((level.clamp(0.0, 1.0) * maximum as f32).round() as u32).clamp(1, maximum.max(1))
}

/// Brillo de la pantalla integrada (0 a 1), o `None` si no hay `backlight`.
pub fn brightness() -> Option<f32> {
    read_level(&pick_device(Path::new(BACKLIGHT))?)
}

/// Fija el brillo de la pantalla integrada (0 a 1).
pub fn set_brightness(level: f32) -> Result<(), String> {
    set_brightness_in(Path::new(BACKLIGHT), level, set_through_logind)
}

fn set_brightness_in(
    root: &Path,
    level: f32,
    through_logind: impl Fn(&str, u32) -> Result<(), String>,
) -> Result<(), String> {
    let device = pick_device(root).ok_or("Esta pantalla no tiene brillo regulable")?;
    let name = device
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Nombre de dispositivo de brillo no válido")?
        .to_owned();
    let maximum = read_number(&device.join("max_brightness"))
        .filter(|maximum| *maximum > 0)
        .ok_or("No se pudo leer el brillo máximo")?;
    let raw = raw_level(level, maximum);
    // logind permite cambiarlo al usuario de la sesión activa; si no está, se prueba sysfs.
    through_logind(&name, raw).or_else(|logind_error| {
        fs::write(device.join("brightness"), raw.to_string()).map_err(|error| {
            format!("No se pudo cambiar el brillo (logind: {logind_error}; sysfs: {error})")
        })
    })
}

fn set_through_logind(name: &str, raw: u32) -> Result<(), String> {
    zbus::block_on(async {
        let connection = zbus::Connection::system()
            .await
            .map_err(|error| error.to_string())?;
        connection
            .call_method(
                Some("org.freedesktop.login1"),
                "/org/freedesktop/login1/session/auto",
                Some("org.freedesktop.login1.Session"),
                "SetBrightness",
                &("backlight", name, raw),
            )
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_el_volumen_de_pactl_y_wpctl() {
        let pactl = "Volume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / -18.06 dB\n        balance 0.00\n";
        assert_eq!(parse_pactl(pactl), Some(0.5));
        assert_eq!(parse_pactl("Volume: mono: 65536 / 100% / 0.00 dB"), Some(1.0));
        assert_eq!(parse_pactl("sin porcentaje"), None);
        assert_eq!(parse_wpctl("Volume: 0.35\n"), Some(0.35));
        assert_eq!(parse_wpctl("Volume: 0.80 [MUTED]\n"), Some(0.8));
        assert_eq!(parse_wpctl("Volume:"), None);
    }

    #[test]
    fn el_brillo_crudo_nunca_es_cero_ni_pasa_del_maximo() {
        assert_eq!(raw_level(0.0, 255), 1);
        assert_eq!(raw_level(0.5, 200), 100);
        assert_eq!(raw_level(2.0, 200), 200);
        assert_eq!(raw_level(0.5, 0), 1);
    }

    fn fake_backlight(name: &str, kind: &str, current: u32, maximum: u32) -> PathBuf {
        let root = std::env::temp_dir().join(format!("isla-backlight-{}", std::process::id()));
        let device = root.join(name);
        fs::create_dir_all(&device).unwrap();
        fs::write(device.join("type"), kind).unwrap();
        fs::write(device.join("brightness"), current.to_string()).unwrap();
        fs::write(device.join("max_brightness"), maximum.to_string()).unwrap();
        root
    }

    #[test]
    fn prefiere_raw_lee_el_nivel_y_cae_a_sysfs_sin_logind() {
        let root = fake_backlight("acpi_video0", "firmware", 10, 10);
        let raw = fake_backlight("intel_backlight", "raw", 50, 200);
        assert_eq!(root, raw);
        let device = pick_device(&root).unwrap();
        assert!(device.ends_with("intel_backlight"));
        assert_eq!(read_level(&device), Some(0.25));
        set_brightness_in(&root, 0.5, |_, _| Err("sin logind".into())).unwrap();
        assert_eq!(read_number(&device.join("brightness")), Some(100));
        // Con logind disponible no se toca sysfs.
        set_brightness_in(&root, 1.0, |name, raw| {
            assert_eq!((name, raw), ("intel_backlight", 200));
            Ok(())
        })
        .unwrap();
        assert_eq!(read_number(&device.join("brightness")), Some(100));
        let _ = fs::remove_dir_all(&root);
    }

    /// Necesita un servidor de audio en marcha: `cargo test -- --ignored`.
    #[test]
    #[ignore = "requiere PulseAudio o PipeWire"]
    fn volumen_real_ida_y_vuelta() {
        set_volume(0.4).unwrap();
        let level = volume().unwrap();
        assert!((level - 0.4).abs() < 0.02, "volumen leído: {level}");
        set_volume(0.8).unwrap();
        assert!((volume().unwrap() - 0.8).abs() < 0.02);
    }
}
