use crate::{AppState, arm_timer, emit_snapshot, now_ms};
use std::{
    sync::{Mutex, OnceLock},
    thread,
};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, MSLLHOOKSTRUCT, SetWindowsHookExW,
        TranslateMessage, WH_MOUSE_LL, WM_MOUSEMOVE,
    },
};

struct HoverState {
    app: AppHandle,
    window: WebviewWindow,
    pill: (i32, i32, i32, i32),
    expanded: (i32, i32, i32, i32),
    inside: bool,
}

static STATE: OnceLock<Mutex<Option<HoverState>>> = OnceLock::new();

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam.0 as u32 == WM_MOUSEMOVE {
        let point = unsafe { *(lparam.0 as *const MSLLHOOKSTRUCT) }.pt;
        // Solo se decide bajo el lock; las llamadas a Tauri van al hilo principal para que
        // el callback vuelva enseguida (Windows retira los hooks de bajo nivel lentos).
        let change = STATE
            .get()
            .and_then(|state| state.try_lock().ok())
            .and_then(|mut guard| {
                let state = guard.as_mut()?;
                let in_pill = contains(state.pill, point.x, point.y);
                let in_expanded = contains(state.expanded, point.x, point.y);
                let next = if state.inside { in_expanded } else { in_pill };
                (next != state.inside).then(|| {
                    state.inside = next;
                    (state.app.clone(), state.window.clone(), next)
                })
            });
        if let Some((app, window, inside)) = change {
            let emitter = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = window.set_ignore_cursor_events(!inside);
                if let Some(state) = emitter.try_state::<std::sync::Arc<AppState>>() {
                    let input = if inside {
                        isla_core::UserInput::HoverEnter
                    } else {
                        isla_core::UserInput::HoverLeave
                    };
                    if let Ok(snapshot) = state
                        .engine
                        .lock()
                        .map(|mut engine| engine.input(input, now_ms()))
                    {
                        emit_snapshot(&emitter, &snapshot);
                        arm_timer(state.inner(), &snapshot);
                    }
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn contains(rect: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3
}

pub fn start(app: AppHandle, window: WebviewWindow) {
    let app_for_hook = app.clone();
    let window_for_hook = window.clone();
    let _ = STATE.set(Mutex::new(None));
    if let Some(state) = STATE.get()
        && let Ok(mut state) = state.lock()
    {
        *state = Some(HoverState {
            app: app_for_hook,
            window: window_for_hook,
            pill: (0, 0, 0, 0),
            expanded: (0, 0, 0, 0),
            inside: false,
        });
    }
    // El estado ya existe: ahora sí se pueden calcular los rectángulos.
    update_rect(&window);
    thread::spawn(|| unsafe {
        let hook =
            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0).expect("install mouse hook");
        let mut message = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hook);
    });
}

pub fn update_rect(window: &WebviewWindow) {
    let Ok(position) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let width = size.width as i32;
    let height = size.height as i32;
    let left = position.x;
    let top = position.y;
    let pill_width = (180.0 * scale).round() as i32;
    let pill_height = (36.0 * scale).round() as i32;
    let pill_left = left + (width - pill_width) / 2;
    let pill = (pill_left, top, pill_left + pill_width, top + pill_height);
    let expanded = (left, top, left + width, top + height);
    if let Some(state) = STATE.get()
        && let Ok(mut guard) = state.lock()
        && let Some(current) = guard.as_mut()
    {
        current.pill = pill;
        current.expanded = expanded;
    }
}
