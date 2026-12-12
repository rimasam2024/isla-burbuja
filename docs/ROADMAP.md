# Isla Burbuja — Roadmap técnico (Android + Windows + macOS, iOS en Fase 8)

## Contexto
Carpeta `G:/Proyectos/Isla Burbuja` vacía. Objetivo: una isla dinámica propia, inspirada en las funciones de Material Capsule pero **sin su nombre, marca ni recursos**, gratuita y sin muros de pago, con integración con `Comidas`.
Decisiones tomadas con el usuario: **Tauri 2 + Rust** en escritorio, **Windows + macOS + Android**, **iOS como Fase 8** (solo Live Activities y widgets) y distribución por **GitHub Releases**.
Proyectos existentes que se reutilizan:
- `G:/Proyectos/Comidas`: PWA con Supabase (auth, Postgres con RLS y Realtime) y la Edge Function `send-reminders`.


---

## 1. Arquitectura y stack

```
isla-core/        Rust (workspace). Protocolo de eventos (serde), modelo de "tarjetas",
                  config JSON + migraciones de esquema, sync E2E, cliente Comidas,
                  criptografía. Sin UI. Expuesto con UniFFI → Kotlin (Android) y Swift (iOS).
isla-desktop/     Tauri 2. Backend Rust = isla-core + capa nativa por SO.
  src-tauri/platform/windows/   windows-rs (WinRT + Win32)
  src-tauri/platform/macos/     objc2 / IOKit / CoreAudio
  ui/                           Svelte 5 + TypeScript; tokens M3 Expressive propios
                                (material-color-utilities para color dinámico)
isla-android/     Kotlin + Jetpack Compose + M3 Expressive; isla-core vía UniFFI (.so con cargo-ndk)
isla-ios/         (Fase 8) Swift + ActivityKit/WidgetKit; isla-core vía UniFFI
```

Principios:
- **Basado en eventos, sin sondeo continuo.** Cada fuente (multimedia, notificación, hardware) emite `IslandEvent` → un *scheduler* de prioridades en `isla-core` decide qué tarjeta se muestra (llamada > multimedia > descarga > sistema). La misma lógica sirve en todas las plataformas.
- **Proveedores de tarjetas como plugins** (`trait CardProvider`): Comidas es el primero. Añadir una fuente no toca el motor.
- **Ventana de escritorio:** transparente, sin bordes, `always_on_top`, `skip_taskbar` y `set_ignore_cursor_events(true)` en reposo. En ese modo la ventana no recibe el ratón, así que el *hover* lo detecta Rust con un hook de bajo nivel del ratón (Windows) o un monitor global (macOS), que solo reacciona dentro del rectángulo de la isla y entonces desactiva el click-through. En macOS se usa un `NSPanel` (plugin `tauri-nspanel`) con nivel de barra de estado y `canJoinAllSpaces | fullScreenAuxiliary`, alineado con el notch.
- **Android:** ventana `TYPE_ACCESSIBILITY_OVERLAY` desde el `AccessibilityService` (se dibuja sobre la barra de estado), con `TYPE_APPLICATION_OVERLAY` como respaldo. Se posiciona con `WindowInsets.displayCutout` y calibración manual.
- Las versiones de las APIs (Tauri 2, UniFFI, M3 Expressive y las APIs de macOS) **se verifican con Context7 en la Fase 0**: este roadmap no las ha contrastado.

## 2. Fases

Cada fase indica sus entregables, dependencias y criterios de aceptación (CA). Reparto del equipo de IA: Claude diseña las interfaces y revisa; Codex se encarga de la capa nativa y la seguridad; OpenCode/Kilo de tests y documentación; Gemini analiza y revisa los cambios grandes.

### Fase 0 — Cimientos (1 semana)
- Monorepo, CI en GitHub Actions (Android, Windows y macOS) y lint (clippy, ktlint).
- Esquema del protocolo `IslandEvent`/`Card` v1, con tests de serialización.
- Spike: ventana Tauri en click-through con *hover* en Windows y macOS; UniFFI con un "hola" desde Kotlin.
- CA: las tres builds en verde en CI; el spike muestra la isla y la expande al pasar el ratón en Windows.

### Fase 1 — Core, temas M3 Expressive y render base
- `isla-core`: scheduler, máquina de estados de la isla (reposo → mini → compacta → expandida) y config JSON versionada.
- Motor de temas: color dinámico (Material You en Android; color de acento del sistema en Windows y macOS), claro/oscuro, colores propios y set de transiciones (resortes M3 Expressive) definidas una vez como tokens y llevadas a Compose y CSS.
- Android: modos cápsula, mini-cápsula, Circles y Arcs; calibración de posición y tamaño en dp con vista previa.
- Escritorio: anclaje al borde superior, elección de monitor (con soporte para varios) y escalado por DPI.
- CA: animaciones a 60/120 fps sin *jank* (perfilado), cambio de tema en caliente, la posición sobrevive a la rotación y al cambio de monitor.

### Fase 2 — Multimedia, notificaciones y eventos
- **Android:** `MediaSessionManager.getActiveSessions` (con `NotificationListenerService` como credencial); seekbar y carátula estática o giratoria; respuesta rápida con `RemoteInput`; tarjeta de llamada (notificaciones de categoría `call` + `TelecomManager`); progreso de descargas (leyendo `EXTRA_PROGRESS` de las notificaciones de Chrome, Telegram y Play); eventos de batería, Bluetooth, Wi-Fi, ubicación, ahorro de batería y desbloqueo por `BroadcastReceiver`.
- **Windows:** SMTC (`GlobalSystemMediaTransportControlsSessionManager`); notificaciones con `UserNotificationListener` (**exige identidad de paquete**: MSIX o *sparse package*, ver Riesgos); descargas vigilando `.crdownload`/`.part` en las carpetas configuradas; USB (`CM_Register_Notification`); Bluetooth (`DeviceWatcher`); batería (`GetSystemPowerStatus`); CPU/RAM/red (`sysinfo`, opcional, a 1 Hz y solo con la isla visible); micrófono y cámara en uso (`CapabilityAccessManager\ConsentStore`).
- **macOS:** multimedia con MediaRemote, **restringido desde macOS 15.4** (se sustituye por un adaptador; sin verificar); USB con IOKit; micrófono con `kAudioDevicePropertyDeviceIsRunningSomewhere`; batería con IOPowerSources. **Las notificaciones de otras apps no tienen API pública en macOS:** solo se muestran las propias y las sincronizadas desde Android (Fase 6).
- CA: Spotify, navegador y VLC se controlan desde la isla en los tres SO; las notificaciones de Android se pueden responder desde la isla; conectar unos auriculares genera su tarjeta en menos de 1 s.

### Fase 3 — Sliders, gestos, atajos, utilidades y personalización total
- **Android:** brillo (`WRITE_SETTINGS`), volumen, intensidad de linterna (`turnOnTorchWithStrengthLevel`, API 33+, con encendido/apagado de respaldo), lanzador con buscador, contactos rápidos y gestor de códigos QR/barras (ZXing, local); gestos de toque, doble toque, pulsación larga, deslizamientos y *scroll-to-top* (con `AccessibilityService.performGlobalAction`/scroll en el nodo).
- **Escritorio:** volumen maestro y por app (WASAPI `IAudioSessionManager2`; CoreAudio en macOS), brillo por DDC/CI (`dxva2` en Windows; IOAVService en Apple Silicon), lanzador de programas y scripts, historial del portapapeles, visor de QR y atajos globales (`tauri-plugin-global-shortcut`) configurables.
- Todo desbloqueado: no existe ningún flag "pro". Exportar/importar la configuración en JSON (esquema versionado y validado).
- CA: cada slider responde en menos de 50 ms; una configuración exportada en Android se importa en PC (claves comunes) sin errores.

### Fase 4 — Módulo `Comidas` (público)
- Primer paso: leer el esquema real (`Comidas/supabase/migrations`) y la RLS.
- Cliente en `isla-core`: Supabase Auth (OTP o *magic link* con PKCE y *deep link* `islaburbuja://auth`), PostgREST para leer el menú de hoy, la despensa y la lista de la compra, y Realtime para cambios en vivo. La URL del proyecto Supabase es configurable (cada usuario puede usar su propia instancia).
- Tarjetas: "Hoy comes…", recordatorio de descongelar o de compra, y acciones rápidas (marcar como hecho, añadir a la lista, abrir la PWA en la vista exacta).
- El acceso se basa en la cuenta de Comidas del usuario; los datos de otros los protege la RLS. Documentación para usuarios en `docs/comidas.md`.
- CA: con una cuenta de prueba, el cambio en la PWA aparece en la isla en menos de 2 s; sin sesión, el módulo se puede ocultar y no hace llamadas.

### Fase 5 — Descartada
Decisión del propietario (2026-12-13): no se integra ningún módulo privado en este proyecto. Se mantiene la numeración del resto de fases.

### Fase 6 — Sincronización Android ↔ PC (opcional)
- Emparejamiento por QR (intercambio X25519) y canal E2E (Noise XX, crate `snow`).
- Transporte: directo por LAN (mDNS) o Tailscale; si no hay ruta directa, relay opcional a través de Supabase Realtime **con los mensajes ya cifrados** (el relay no ve el contenido).
- Sincroniza preferencias (CRDT LWW por clave), el estado de la tarjeta activa, el espejo de notificaciones del móvil en el PC y acciones remotas (pausar música, responder).
- CA: notificación del móvil visible en el PC en menos de 1 s en la LAN; desemparejar invalida las claves.

### Fase 7 — Optimización, restricciones del SO y distribución
- Android: sin *wakelocks* ni sondeos, recomposiciones mínimas (Baseline Profiles); guía por fabricante (Xiaomi, Samsung, OnePlus…) para excluir la app de la optimización de batería; servicio en primer plano solo cuando sea imprescindible.
- Escritorio: objetivo de < 1 % de CPU en reposo; WebView en pausa con la isla contraída; RAM medida (objetivo < 80 MB contando WebView2, sin verificar).
- Ocultación automática a pantalla completa (Windows: `SHQueryUserNotificationState`; macOS: espacios en pantalla completa) con una lista de excepciones.
- Distribución por **GitHub Releases**: APK firmada (flavor `public`), MSIX con certificado de firma, `.dmg` firmado y notarizado (cuenta de Apple Developer de pago, ver Riesgos) y actualizador de Tauri con firma.
- CA: 24 h en reposo con < 1 % de batería atribuible en Android; instaladores firmados que pasan SmartScreen y Gatekeeper.

### Fase 8 — iOS
- Swift + ActivityKit (Dynamic Island en iPhone 14 Pro o posterior) + WidgetKit; `isla-core` vía UniFFI.
- Alcance real: Live Activities de Comidas y de la sincronización con el PC. **No es posible:** controlar la multimedia de otras apps, leer notificaciones ajenas ni ofrecer sliders o superposiciones.
- Las actualizaciones remotas de una Live Activity necesitan APNs, que exige cuenta de desarrollador de pago.
- CA: la Live Activity de Comidas se actualiza por push.

## 3. Riesgos y mitigaciones
| Riesgo | Mitigación |
|---|---|
| Android 13+ restringe la accesibilidad en APK instaladas fuera de una tienda ("ajustes restringidos") | Guía de activación dentro de la app; GitHub Releases evita la política de Play |
| Los fabricantes matan los servicios en segundo plano | Guía por fabricante, detección y aviso en la app, reconexión idempotente |
| `UserNotificationListener` necesita identidad de paquete | Distribuir como MSIX o *sparse package* desde la Fase 2 |
| macOS: MediaRemote restringido; sin API para notificaciones ajenas | Adaptador alternativo para la multimedia; notificaciones desde Android vía la sincronización |
| Juegos a pantalla completa exclusiva tapan o pierden la isla | Detectarlo y ocultar la isla; ventana sin activación (`WS_EX_NOACTIVATE`) para no robar el foco |
| El click-through y el *hover* chocan | Hook de ratón limitado al rectángulo de la isla; sin sondeo |
| Firma y notarización de Apple de pago | Decidir en la Fase 7; mientras tanto, build sin notarizar solo para uso propio |
| WebView2 consume más RAM de la estimada | Medir en la Fase 1; si supera el objetivo, renderizar la isla contraída de forma nativa (Direct2D/Core Animation) |

## Antes de empezar la Fase 0
Comprobar en Context7 las APIs de Tauri 2 (click-through, `always_on_top`, plugins nspanel y global-shortcut), UniFFI y M3 Expressive, y corregir este roadmap si algo cambió.
