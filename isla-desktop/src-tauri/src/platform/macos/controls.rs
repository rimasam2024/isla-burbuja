//! Volumen (CoreAudio) y brillo (DisplayServices) de macOS, bajo demanda y sin sondeos.
//!
//! El brillo usa `DisplayServices`, un framework privado de Apple que se carga en ejecución con
//! `dlopen`: si no existe, el slider se muestra como no disponible en lugar de fallar al enlazar.
//! Solo cubre la pantalla integrada; los monitores externos (DDC por IOAVService) quedan fuera.
use std::ffi::{CString, c_char, c_int, c_void};

#[repr(C)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

const SYSTEM_OBJECT: u32 = 1;
const DEFAULT_OUTPUT_DEVICE: u32 = 0x644F_7574; // 'dOut'
const SCOPE_GLOBAL: u32 = 0x676C_6F62; // 'glob'
const SCOPE_OUTPUT: u32 = 0x6F75_7470; // 'outp'
const VOLUME_SCALAR: u32 = 0x766F_6C6D; // 'volm'
const ELEMENT_MAIN: u32 = 0;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectHasProperty(object: u32, address: *const AudioObjectPropertyAddress) -> u8;
    fn AudioObjectGetPropertyData(
        object: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: *mut u32,
        data: *mut c_void,
    ) -> i32;
    fn AudioObjectSetPropertyData(
        object: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        data_size: u32,
        data: *const c_void,
    ) -> i32;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

fn default_output() -> Option<u32> {
    let address = AudioObjectPropertyAddress {
        selector: DEFAULT_OUTPUT_DEVICE,
        scope: SCOPE_GLOBAL,
        element: ELEMENT_MAIN,
    };
    let mut device = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `address`, `size` y `device` viven durante la llamada y el tamaño coincide.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            &address,
            0,
            std::ptr::null(),
            &mut size,
            (&mut device as *mut u32).cast(),
        )
    };
    (status == 0 && device != 0).then_some(device)
}

/// Elementos con control de volumen: el principal o, si no lo hay, los canales 1 y 2.
fn volume_elements(device: u32) -> Vec<u32> {
    let has = |element: u32| {
        let address = AudioObjectPropertyAddress {
            selector: VOLUME_SCALAR,
            scope: SCOPE_OUTPUT,
            element,
        };
        // SAFETY: `address` es válido durante la llamada.
        unsafe { AudioObjectHasProperty(device, &address) != 0 }
    };
    if has(ELEMENT_MAIN) {
        vec![ELEMENT_MAIN]
    } else {
        [1, 2].into_iter().filter(|e| has(*e)).collect()
    }
}

/// Volumen de salida actual (0 a 1), o `None` si el dispositivo no lo permite.
pub fn volume() -> Option<f32> {
    let device = default_output()?;
    let elements = volume_elements(device);
    let mut total = 0.0;
    for element in &elements {
        let address = AudioObjectPropertyAddress {
            selector: VOLUME_SCALAR,
            scope: SCOPE_OUTPUT,
            element: *element,
        };
        let mut value = 0f32;
        let mut size = size_of::<f32>() as u32;
        // SAFETY: los punteros viven durante la llamada y `size` coincide con `f32`.
        let status = unsafe {
            AudioObjectGetPropertyData(
                device,
                &address,
                0,
                std::ptr::null(),
                &mut size,
                (&mut value as *mut f32).cast(),
            )
        };
        if status != 0 {
            return None;
        }
        total += value;
    }
    (!elements.is_empty()).then(|| (total / elements.len() as f32).clamp(0.0, 1.0))
}

/// Fija el volumen de salida (0 a 1).
pub fn set_volume(level: f32) -> Result<(), String> {
    let device = default_output().ok_or("No hay dispositivo de salida de audio")?;
    let elements = volume_elements(device);
    if elements.is_empty() {
        return Err("Este dispositivo de salida no permite cambiar el volumen".into());
    }
    let value = level.clamp(0.0, 1.0);
    for element in elements {
        let address = AudioObjectPropertyAddress {
            selector: VOLUME_SCALAR,
            scope: SCOPE_OUTPUT,
            element,
        };
        // SAFETY: `address` y `value` viven durante la llamada y el tamaño coincide con `f32`.
        let status = unsafe {
            AudioObjectSetPropertyData(
                device,
                &address,
                0,
                std::ptr::null(),
                size_of::<f32>() as u32,
                (&value as *const f32).cast(),
            )
        };
        if status != 0 {
            return Err(format!("CoreAudio rechazó el volumen (código {status})"));
        }
    }
    Ok(())
}

type GetBrightness = unsafe extern "C" fn(u32, *mut f32) -> i32;
type SetBrightness = unsafe extern "C" fn(u32, f32) -> i32;

fn display_services<T>(symbol: &str) -> Option<T> {
    let path = CString::new("/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices").ok()?;
    let name = CString::new(symbol).ok()?;
    // SAFETY: cadenas C válidas; el resultado se comprueba antes de usarlo y `T` es un puntero a función.
    unsafe {
        let handle = dlopen(path.as_ptr(), 1); // RTLD_LAZY
        if handle.is_null() {
            return None;
        }
        let pointer = dlsym(handle, name.as_ptr());
        if pointer.is_null() {
            return None;
        }
        Some(std::mem::transmute_copy::<*mut c_void, T>(&pointer))
    }
}

/// Brillo de la pantalla principal (0 a 1), o `None` si no se puede leer.
pub fn brightness() -> Option<f32> {
    let get: GetBrightness = display_services("DisplayServicesGetBrightness")?;
    let mut value = 0f32;
    // SAFETY: `value` vive durante la llamada; `CGMainDisplayID` no tiene precondiciones.
    let status = unsafe { get(CGMainDisplayID(), &mut value) };
    (status == 0).then(|| value.clamp(0.0, 1.0))
}

/// Fija el brillo de la pantalla principal (0 a 1).
pub fn set_brightness(level: f32) -> Result<(), String> {
    let set: SetBrightness = display_services("DisplayServicesSetBrightness")
        .ok_or("El brillo de esta pantalla no se puede cambiar")?;
    // SAFETY: llamada FFI con valores simples; el id de pantalla viene de CoreGraphics.
    let status = unsafe { set(CGMainDisplayID(), level.clamp(0.0, 1.0)) };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("No se pudo cambiar el brillo (código {status})"))
    }
}
