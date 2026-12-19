//! Volumen (PulseAudio/PipeWire) y brillo (backlight) de Linux, bajo demanda y sin sondeos.
//!
//! El volumen usa `pactl` (también lo ofrece `pipewire-pulse`) y, si no existe, `wpctl`
//! (WirePlumber). El brillo lee `/sys/class/backlight` y lo cambia a través de `logind`
//! (sin permisos especiales en una sesión activa) o, si no está, escribiendo en sysfs.
//! Los monitores externos se regulan por DDC/CI con `ddcutil` (si está instalado y el usuario
//! tiene acceso a `/dev/i2c-*`). Como `ddcutil` tarda cientos de milisegundos, la detección
//! corre en segundo plano y las escrituras se juntan: solo se envía el último valor pedido.
//! El volumen por aplicación usa los `sink-input` de `pactl` (también de `pipewire-pulse`).
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;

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

/// Brillo (0 a 1): el de la pantalla integrada y, si no hay, el del primer monitor externo
/// por DDC. `None` si no hay ninguno regulable.
pub fn brightness() -> Option<f32> {
    refresh_displays_if_stale();
    pick_device(Path::new(BACKLIGHT))
        .and_then(|device| read_level(&device))
        .or_else(|| {
            DISPLAYS
                .lock()
                .ok()?
                .displays
                .first()
                .map(|display| display.level)
        })
}

/// Fija el brillo (0 a 1) de la pantalla integrada y de todos los monitores externos DDC.
pub fn set_brightness(level: f32) -> Result<(), String> {
    let internal = set_brightness_in(Path::new(BACKLIGHT), level, set_through_logind);
    let external = queue_ddc(level);
    match (internal, external) {
        (Err(error), false) => Err(error),
        _ => Ok(()),
    }
}

/// Monitor externo con DDC/CI: número de `ddcutil`, brillo máximo y último nivel conocido.
#[derive(Clone, Debug, PartialEq)]
struct Display {
    number: u32,
    maximum: u32,
    level: f32,
}

#[derive(Default)]
struct DisplayCache {
    displays: Vec<Display>,
    refreshed: Option<Instant>,
    refreshing: bool,
    pending: Option<f32>,
    writing: bool,
}

static DISPLAYS: Mutex<DisplayCache> = Mutex::new(DisplayCache {
    displays: Vec::new(),
    refreshed: None,
    refreshing: false,
    pending: None,
    writing: false,
});

/// Los monitores no cambian a menudo: se vuelve a mirar como mucho una vez por minuto, y solo
/// cuando alguien pide el brillo (no hay sondeo).
const DISPLAY_TTL: Duration = Duration::from_secs(60);

/// Lanza en segundo plano la detección de monitores DDC si la última es antigua.
fn refresh_displays_if_stale() {
    {
        let Ok(mut cache) = DISPLAYS.lock() else {
            return;
        };
        let fresh = cache
            .refreshed
            .is_some_and(|time| time.elapsed() < DISPLAY_TTL);
        if fresh || cache.refreshing {
            return;
        }
        cache.refreshing = true;
    }
    std::thread::Builder::new()
        .name("isla-linux-ddc".into())
        .spawn(|| {
            let displays = detect_displays();
            if let Ok(mut cache) = DISPLAYS.lock() {
                cache.displays = displays;
                cache.refreshed = Some(Instant::now());
                cache.refreshing = false;
            }
        })
        .ok();
}

/// Detección inicial (la llama `linux::start`).
pub fn prepare() {
    refresh_displays_if_stale();
}

fn detect_displays() -> Vec<Display> {
    let Some(text) = run("ddcutil", &["detect", "--brief"]) else {
        return Vec::new();
    };
    parse_ddc_displays(&text)
        .into_iter()
        .filter_map(|number| {
            let text = run(
                "ddcutil",
                &["getvcp", "10", "--brief", "--display", &number.to_string()],
            )?;
            let (current, maximum) = parse_ddc_value(&text)?;
            Some(Display {
                number,
                maximum,
                level: (current as f32 / maximum as f32).clamp(0.0, 1.0),
            })
        })
        .collect()
}

/// Guarda el último valor pedido y, si no hay un hilo escribiendo, lo lanza. Devuelve `false`
/// si no hay monitores DDC conocidos.
fn queue_ddc(level: f32) -> bool {
    {
        let Ok(mut cache) = DISPLAYS.lock() else {
            return false;
        };
        if cache.displays.is_empty() {
            return false;
        }
        cache.pending = Some(level.clamp(0.0, 1.0));
        if cache.writing {
            return true;
        }
        cache.writing = true;
    }
    let spawned = std::thread::Builder::new()
        .name("isla-linux-ddc-set".into())
        .spawn(|| loop {
            let (level, displays) = {
                let Ok(mut cache) = DISPLAYS.lock() else {
                    return;
                };
                match cache.pending.take() {
                    Some(level) => (level, cache.displays.clone()),
                    None => {
                        cache.writing = false;
                        return;
                    }
                }
            };
            for display in &displays {
                let raw = raw_level(level, display.maximum);
                run(
                    "ddcutil",
                    &[
                        "setvcp",
                        "10",
                        &raw.to_string(),
                        "--display",
                        &display.number.to_string(),
                    ],
                );
            }
            if let Ok(mut cache) = DISPLAYS.lock() {
                for display in &mut cache.displays {
                    display.level = level;
                }
            }
        })
        .is_ok();
    if !spawned && let Ok(mut cache) = DISPLAYS.lock() {
        cache.writing = false;
    }
    spawned
}

/// `ddcutil detect --brief`: `Display 1` por cada monitor válido (los `Invalid display`
/// no admiten DDC y se ignoran).
fn parse_ddc_displays(text: &str) -> Vec<u32> {
    text.lines()
        .filter_map(|line| line.strip_prefix("Display ")?.trim().parse().ok())
        .collect()
}

/// `getvcp 10 --brief`: `VCP 10 C 75 100` (valor actual y máximo).
fn parse_ddc_value(text: &str) -> Option<(u32, u32)> {
    let mut tokens = text.split_whitespace();
    (tokens.next()? == "VCP").then_some(())?;
    tokens.next()?;
    (tokens.next()? == "C").then_some(())?;
    let current = tokens.next()?.parse().ok()?;
    let maximum: u32 = tokens.next()?.parse().ok()?;
    (maximum > 0).then_some((current, maximum))
}

/// Aplicación con audio y su volumen (0 a 1); el contrato es el mismo que en Windows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppVolume {
    pub name: String,
    pub volume: f32,
}

struct SinkInput {
    id: u32,
    name: String,
    volume: f32,
}

/// Aplicaciones que están reproduciendo audio, agrupadas por nombre (una app puede abrir
/// varias corrientes).
pub fn app_volumes() -> Vec<AppVolume> {
    let Some(text) = run("pactl", &["list", "sink-inputs"]) else {
        return Vec::new();
    };
    let mut apps: Vec<AppVolume> = Vec::new();
    for input in parse_sink_inputs(&text) {
        match apps.iter_mut().find(|app| app.name == input.name) {
            Some(app) => app.volume = app.volume.max(input.volume),
            None => apps.push(AppVolume {
                name: input.name,
                volume: input.volume,
            }),
        }
    }
    apps
}

/// Fija el volumen (0 a 1) de todas las corrientes de la aplicación `name`.
pub fn set_app_volume(name: &str, level: f32) -> Result<(), String> {
    let text = run("pactl", &["list", "sink-inputs"])
        .ok_or("No hay servidor de audio (PulseAudio o PipeWire)")?;
    let percent = format!("{}%", (level.clamp(0.0, 1.0) * 100.0).round() as u32);
    let ids: Vec<u32> = parse_sink_inputs(&text)
        .into_iter()
        .filter(|input| input.name == name)
        .map(|input| input.id)
        .collect();
    if ids.is_empty() {
        return Err(format!("{name} ya no está reproduciendo audio"));
    }
    let failed = ids
        .iter()
        .filter(|id| {
            run(
                "pactl",
                &["set-sink-input-volume", &id.to_string(), &percent],
            )
            .is_none()
        })
        .count();
    if failed == ids.len() {
        Err(format!("No se pudo cambiar el volumen de {name}"))
    } else {
        Ok(())
    }
}

/// Bloques `Sink Input #N` de `pactl list sink-inputs`. El nombre es `application.name` o,
/// si falta, el binario del proceso.
fn parse_sink_inputs(text: &str) -> Vec<SinkInput> {
    #[derive(Default)]
    struct Block {
        id: u32,
        volume: Option<f32>,
        name: Option<String>,
        binary: Option<String>,
    }
    fn finish(block: Block, out: &mut Vec<SinkInput>) {
        if let (Some(volume), Some(name)) = (block.volume, block.name.or(block.binary)) {
            out.push(SinkInput {
                id: block.id,
                name,
                volume,
            });
        }
    }
    let property = |line: &str, key: &str| -> Option<String> {
        let value = line.strip_prefix(key)?.trim_start().strip_prefix('=')?;
        Some(value.trim().trim_matches('"').to_owned()).filter(|value| !value.is_empty())
    };
    let mut out = Vec::new();
    let mut current: Option<Block> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(id) = line.strip_prefix("Sink Input #") {
            if let Some(block) = current.take() {
                finish(block, &mut out);
            }
            current = id.trim().parse().ok().map(|id| Block {
                id,
                ..Block::default()
            });
        } else if let Some(block) = current.as_mut() {
            if line.starts_with("Volume:") && block.volume.is_none() {
                block.volume = parse_pactl(line);
            } else if let Some(value) = property(line, "application.name") {
                block.name = Some(value);
            } else if let Some(value) = property(line, "application.process.binary") {
                block.binary = Some(value);
            }
        }
    }
    if let Some(block) = current {
        finish(block, &mut out);
    }
    out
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

    #[test]
    fn lee_los_monitores_y_el_valor_ddc() {
        let detect = "Display 1\n   I2C bus:  /dev/i2c-5\n   Monitor:  DEL:DELL U2415\n\nInvalid display\n   I2C bus:  /dev/i2c-3\n\nDisplay 2\n   I2C bus:  /dev/i2c-7\n";
        assert_eq!(parse_ddc_displays(detect), vec![1, 2]);
        assert!(parse_ddc_displays("No displays found.\n").is_empty());
        assert_eq!(parse_ddc_value("VCP 10 C 75 100\n"), Some((75, 100)));
        assert_eq!(parse_ddc_value("VCP 10 ERR\n"), None);
        assert_eq!(parse_ddc_value("VCP 10 C 5 0\n"), None);
        assert_eq!(parse_ddc_value(""), None);
    }

    #[test]
    fn lee_las_corrientes_de_audio_por_aplicacion() {
        let text = "Sink Input #52\n\tDriver: protocol-native.c\n\tVolume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / -18.06 dB\n\t\tbalance 0.00\n\tProperties:\n\t\tapplication.name = \"Firefox\"\n\t\tapplication.process.binary = \"firefox\"\nSink Input #60\n\tVolume: mono: 65536 / 100% / 0.00 dB\n\tProperties:\n\t\tapplication.process.binary = \"mpv\"\nSink Input #61\n\tProperties:\n\t\tapplication.name = \"Sin volumen\"\n";
        let inputs = parse_sink_inputs(text);
        assert_eq!(inputs.len(), 2);
        assert_eq!((inputs[0].id, inputs[0].name.as_str(), inputs[0].volume), (52, "Firefox", 0.5));
        assert_eq!((inputs[1].id, inputs[1].name.as_str(), inputs[1].volume), (60, "mpv", 1.0));
        assert!(parse_sink_inputs("").is_empty());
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

    /// Necesita un `ddcutil` falso en el PATH que anote en `$DDC_LOG`.
    #[test]
    #[ignore = "requiere un ddcutil falso en el PATH"]
    fn ddc_detecta_y_junta_las_escrituras() {
        let found = detect_displays();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].number, found[0].maximum), (1, 100));
        DISPLAYS.lock().unwrap().displays = found;
        for step in 1..=20 {
            assert!(queue_ddc(step as f32 / 20.0));
        }
        std::thread::sleep(Duration::from_millis(1500));
        let log = fs::read_to_string(std::env::var("DDC_LOG").unwrap()).unwrap();
        let writes: Vec<&str> = log.lines().filter(|l| l.starts_with("setvcp")).collect();
        assert!(writes.len() < 20, "no se juntaron: {writes:?}");
        assert_eq!(writes.last().copied(), Some("setvcp 10 100 --display 1"));
    }

    /// Necesita PulseAudio o PipeWire con una aplicación reproduciendo (`$APP_NAME`).
    #[test]
    #[ignore = "requiere una aplicación con audio"]
    fn volumen_de_aplicacion_real() {
        let name = std::env::var("APP_NAME").unwrap();
        let apps = app_volumes();
        assert!(apps.iter().any(|app| app.name == name), "apps: {apps:?}");
        set_app_volume(&name, 0.3).unwrap();
        let level = app_volumes().into_iter().find(|app| app.name == name).unwrap();
        assert!((level.volume - 0.3).abs() < 0.02, "volumen: {}", level.volume);
        assert!(set_app_volume("no-existe", 0.5).is_err());
    }
}
