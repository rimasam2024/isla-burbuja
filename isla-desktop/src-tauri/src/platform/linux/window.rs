//! Ventana de la isla en Linux: superficie `layer-shell` en Wayland (si el compositor la admite)
//! y detección de ratón por eventos de GTK, porque en Linux no hay un gancho global del cursor.
//!
//! `libgtk-layer-shell` se carga en tiempo de ejecución con `dlopen`: si no está instalada
//! (p. ej. GNOME) la isla funciona como una ventana normal en vez de no arrancar.
use crate::{AppState, arm_timer, emit_snapshot, now_ms};
use gtk::{cairo, gdk, glib, prelude::*};
use libloading::Library;
use std::{
    ffi::{c_char, c_int, c_void},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Manager, WebviewWindow};

// Valores de las enumeraciones de gtk-layer-shell.
const EDGE_LEFT: c_int = 0;
const EDGE_TOP: c_int = 2;
const LAYER_OVERLAY: c_int = 3;
const KEYBOARD_ON_DEMAND: c_int = 2;

// Tamaños lógicos de la cápsula, los mismos que usa el gancho de Windows.
const PILL_WIDTH: i32 = 180;
const PILL_HEIGHT: i32 = 36;

type Window = *mut c_void;

struct LayerShell {
    _library: Library,
    init_for_window: unsafe extern "C" fn(Window),
    set_layer: unsafe extern "C" fn(Window, c_int),
    set_anchor: unsafe extern "C" fn(Window, c_int, c_int),
    set_margin: unsafe extern "C" fn(Window, c_int, c_int),
    set_keyboard_mode: unsafe extern "C" fn(Window, c_int),
    set_namespace: unsafe extern "C" fn(Window, *const c_char),
}

static LAYER_SHELL: OnceLock<LayerShell> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// `true` si la isla es una superficie `layer-shell` (la posición se da por márgenes).
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn load() -> Option<LayerShell> {
    // SAFETY: se cargan símbolos de la API C pública de gtk-layer-shell con sus firmas oficiales.
    unsafe {
        let library = Library::new("libgtk-layer-shell.so.0").ok()?;
        let is_supported = *library
            .get::<unsafe extern "C" fn() -> c_int>(b"gtk_layer_is_supported\0")
            .ok()?;
        if is_supported() == 0 {
            return None;
        }
        Some(LayerShell {
            init_for_window: *library.get(b"gtk_layer_init_for_window\0").ok()?,
            set_layer: *library.get(b"gtk_layer_set_layer\0").ok()?,
            set_anchor: *library.get(b"gtk_layer_set_anchor\0").ok()?,
            set_margin: *library.get(b"gtk_layer_set_margin\0").ok()?,
            set_keyboard_mode: *library.get(b"gtk_layer_set_keyboard_mode\0").ok()?,
            set_namespace: *library.get(b"gtk_layer_set_namespace\0").ok()?,
            _library: library,
        })
    }
}

/// Prepara la ventana de la isla. Devuelve `true` si quedó como superficie `layer-shell`.
/// Debe llamarse en el hilo principal, después de crear la ventana y antes de colocarla.
pub fn setup(app: &AppHandle, window: &WebviewWindow) -> bool {
    let Ok(gtk_window) = window.gtk_window() else {
        return false;
    };
    let layer = std::env::var_os("WAYLAND_DISPLAY").is_some() && make_layer_surface(&gtk_window);
    ACTIVE.store(layer, Ordering::Relaxed);
    // Sin cursor global: la ventana recibe el ratón solo sobre la cápsula y se amplía al entrar.
    gtk_window.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
    let entering = app.clone();
    gtk_window.connect_enter_notify_event(move |window, _| {
        hover(&entering, window, true);
        glib::Propagation::Proceed
    });
    let leaving = app.clone();
    gtk_window.connect_leave_notify_event(move |window, _| {
        hover(&leaving, window, false);
        glib::Propagation::Proceed
    });
    // Directo a GTK (síncrono): `window.show()` de Tauri se encola y llegaría tarde.
    gtk_window.show();
    set_input_region(&gtk_window, false);
    layer
}

fn make_layer_surface(gtk_window: &gtk::ApplicationWindow) -> bool {
    if LAYER_SHELL.get().is_none() {
        let Some(loaded) = load() else {
            return false;
        };
        let _ = LAYER_SHELL.set(loaded);
    }
    let Some(api) = LAYER_SHELL.get() else {
        return false;
    };
    // gtk-layer-shell exige convertir la ventana antes de que se realice: si Tauri ya la
    // mostró, se oculta y se desrealiza primero.
    if gtk_window.is_realized() {
        gtk_window.hide();
        gtk_window.unrealize();
    }
    let pointer: Window = gtk_window.upcast_ref::<gtk::Window>().as_ptr().cast();
    // SAFETY: `pointer` es un GtkWindow vivo, aún sin realizar, y los valores son los de la API.
    unsafe {
        (api.init_for_window)(pointer);
        (api.set_layer)(pointer, LAYER_OVERLAY);
        (api.set_anchor)(pointer, EDGE_LEFT, 1);
        (api.set_anchor)(pointer, EDGE_TOP, 1);
        // Los paneles de la isla (ajustes, lanzador) necesitan teclado cuando se enfocan.
        (api.set_keyboard_mode)(pointer, KEYBOARD_ON_DEMAND);
        (api.set_namespace)(pointer, c"isla-burbuja".as_ptr());
    }
    true
}

/// Coloca la superficie con márgenes desde la esquina superior izquierda del monitor (px lógicos).
pub fn place(window: &WebviewWindow, x: f64, y: f64) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        let (Some(api), Ok(gtk_window)) = (LAYER_SHELL.get(), target.gtk_window()) else {
            return;
        };
        let pointer: Window = gtk_window.upcast_ref::<gtk::Window>().as_ptr().cast();
        // SAFETY: la ventana ya es una superficie layer-shell (`active()` solo es cierto entonces).
        unsafe {
            (api.set_margin)(pointer, EDGE_LEFT, x.round().max(0.0) as c_int);
            (api.set_margin)(pointer, EDGE_TOP, y.round().max(0.0) as c_int);
        }
    });
}

fn hover(app: &AppHandle, window: &gtk::ApplicationWindow, inside: bool) {
    set_input_region(window, inside);
    let input = if inside {
        isla_core::UserInput::HoverEnter
    } else {
        isla_core::UserInput::HoverLeave
    };
    if let Some(state) = app.try_state::<Arc<AppState>>()
        && let Ok(snapshot) = state
            .engine
            .lock()
            .map(|mut engine| engine.input(input, now_ms()))
    {
        emit_snapshot(app, &snapshot);
        arm_timer(state.inner(), &snapshot);
    }
}

/// Región que recibe el ratón: solo la cápsula en reposo, la ventana entera al expandirse.
fn set_input_region(window: &gtk::ApplicationWindow, expanded: bool) {
    let Some(surface) = window.window() else {
        return;
    };
    let width = window.allocated_width().max(1);
    let height = window.allocated_height().max(1);
    let rectangle = if expanded {
        cairo::RectangleInt::new(0, 0, width, height)
    } else {
        let pill = PILL_WIDTH.min(width);
        cairo::RectangleInt::new((width - pill) / 2, 0, pill, PILL_HEIGHT.min(height))
    };
    surface.input_shape_combine_region(&cairo::Region::create_rectangle(&rectangle), 0, 0);
}
