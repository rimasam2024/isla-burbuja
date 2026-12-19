# Isla Burbuja — Roadmap técnico (Android + Windows + macOS + Linux, iOS en Fase 8)

## Contexto
Carpeta `G:/Proyectos/Isla Burbuja` vacía. Objetivo: una isla dinámica propia, inspirada en las funciones de Material Capsule pero **sin su nombre, marca ni recursos**, gratuita y sin muros de pago, con integración con `Comidas`.
Decisiones tomadas con el usuario: **Tauri 2 + Rust** en escritorio, **Windows + macOS + Linux + Android** (Linux se añade en la Fase 2b, 2026-12-13), **iOS como Fase 8** (solo Live Activities y widgets) y distribución por **GitHub Releases**.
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
  src-tauri/platform/linux/     zbus (D-Bus: MPRIS, notificaciones, UPower), gtk-layer-shell, udev
  ui/                           Svelte 5 + TypeScript; tokens M3 Expressive propios
                                (material-color-utilities para color dinámico)
isla-android/     Kotlin + Jetpack Compose + M3 Expressive; isla-core vía UniFFI (.so con cargo-ndk)
isla-ios/         (Fase 8) Swift + ActivityKit/WidgetKit; isla-core vía UniFFI
```

Principios:
- **Basado en eventos, sin sondeo continuo.** Cada fuente (multimedia, notificación, hardware) emite `IslandEvent` → un *scheduler* de prioridades en `isla-core` decide qué tarjeta se muestra (llamada > multimedia > descarga > sistema). La misma lógica sirve en todas las plataformas.
- **Proveedores de tarjetas como plugins** (`trait CardProvider`): Comidas es el primero. Añadir una fuente no toca el motor.
- **Ventana de escritorio:** transparente, sin bordes, `always_on_top`, `skip_taskbar` y `set_ignore_cursor_events(true)` en reposo. En ese modo la ventana no recibe el ratón, así que el *hover* lo detecta Rust con un hook de bajo nivel del ratón (Windows) o un monitor global (macOS), que solo reacciona dentro del rectángulo de la isla y entonces desactiva el click-through. En macOS se usa un `NSPanel` (plugin `tauri-nspanel`) con nivel de barra de estado y `canJoinAllSpaces | fullScreenAuxiliary`, alineado con el notch. En **Linux** la ventana depende del servidor gráfico: en X11 se usa `_NET_WM_STATE_ABOVE` con región de entrada vacía para el click-through; en Wayland una ventana normal no puede estar siempre encima ni fijar su posición, así que se usa `wlr-layer-shell` (`gtk-layer-shell`) donde el compositor lo soporte (Hyprland, Sway, KDE), con XWayland como respaldo en GNOME (sin verificar).
- **Esquema de personalización:** perfiles, apariencia, animaciones y eventos comparten un único esquema JSON versionado definido en `isla-core` (Fase 2b). Compose y Svelte solo lo leen y lo muestran; no tienen modelos propios.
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
- **Linux (se completa en la Fase 2b):** multimedia por MPRIS (D-Bus, `zbus`), batería por UPower, USB por udev y Bluetooth por BlueZ, todo por señales y sin sondeo. Notificaciones de otras apps vigilando `org.freedesktop.Notifications` como monitor de D-Bus (sin verificar; en Wayland y con sandbox Flatpak puede estar restringido).
- CA: Spotify, navegador y VLC se controlan desde la isla en los tres SO; las notificaciones de Android se pueden responder desde la isla; conectar unos auriculares genera su tarjeta en menos de 1 s.

### Fase 2b — Personalización total y catálogo completo de eventos
Depende de las Fases 1 y 2. Todo queda desbloqueado: no hay límite de eventos activos ni flags «pro». El esquema se diseña primero en `isla-core`; las interfaces se construyen después.

**1. Esquema JSON versionado y migraciones** (primer entregable, bloquea el resto)
- Define `profiles`, `appearance`, `motion`, `haptics`, `visibility` y `events`, con migración desde el esquema actual de `IslandConfig` y validación al importar.
- Exportar/importar sigue siendo JSON y debe poder cargarse entre Android y escritorio (las claves específicas de una plataforma se ignoran en la otra, no fallan).
- Tests de serialización, migración y de rechazo de valores fuera de rango.

**2. Perfiles por resolución y orientación**
- Cada perfil guarda tamaño, posición X/Y y aspecto de la cápsula, y se elige por clave: Android = resolución + orientación; escritorio = monitor (identificador + resolución + escala) con horizontal/vertical.
- Si no hay perfil para la clave actual, se crea a partir del más parecido. Cambiar de monitor o de orientación aplica el perfil sin reiniciar.

**3. Apariencia de la cápsula**
- Color y transparencia independientes para modo día y modo noche; Material You en Android y color de acento del sistema en escritorio (también en Linux, por el portal de apariencia de XDG, sin verificar).
- Contorno, sombra, degradado del recorte, luz suave (glow) y efecto visual al tocar.
- Vista previa en vivo en ambas interfaces.

**4. Motor de animaciones**
- Estilos de expansión «Como una fruta» (orgánico) y «Como un robot» (geométrico), definidos como tokens de `isla-core` sobre los resortes M3 ya existentes.
- Rebote: Ninguno, Normal, Alto y Máx. Duración: slider porcentual con `-` y `+`. Opción «Disminuir animaciones» que además respeta la preferencia de movimiento reducido del sistema.
- Vista previa con botón «Animar», selector de estado (contraída o mini) y tema claro/oscuro.

**5. Hápticos granulares (Android)**
- Intensidad No, Suave, Media o Fuerte, y activación independiente para apertura y cierre, gestos y dentro de la app (usa `VibrationEffect` y `HapticFeedbackConstants`; se comprueba en Context7).

**6. Visibilidad global y por aplicación**
- Interruptor de tarjetas en la pantalla de bloqueo (parte ya hecha con `LockScreenGuard`) y lista de apps instaladas con nombre y paquete para ocultar la isla por app, p. ej. en juegos.
- Escritorio: la misma regla por proceso o ventana en primer plano, junto con la ocultación a pantalla completa de la Fase 7.

**7. Catálogo completo de eventos de la mini cápsula** (sin límite de activos)
- Hoy `SystemKind` cubre batería, carga, Bluetooth, USB, Wi-Fi, ubicación, ahorro de batería, desbloqueo, micrófono y cámara. Se añaden o completan:
  - Energía: carga detenida y batería baja con umbral configurable (por defecto 5 %).
  - Conectividad: Wi-Fi conectado/desconectado, hotspot, VPN y auriculares conectados/desconectados.
  - Sonido: modo (sonido, vibración, silencio) y No molestar.
  - Pantalla: brillo adaptativo, tema oscuro y giro automático.
  - Hardware: USB conectado/desconectado y batería de periféricos (Bluetooth GATT estándar; protocolos propietarios como el de AirPods quedan fuera salvo que se verifique que son viables).
- Android: `BroadcastReceiver`, `ContentObserver` y `ConnectivityManager.NetworkCallback`. Escritorio: equivalentes por SO; los que no existan en una plataforma (p. ej. giro automático en un sobremesa) se omiten con motivo y no se simulan.
- Prioridad en el scheduler: los eventos de sistema siguen por debajo de llamada, multimedia y descarga.

**8. Editor visual de 4 pestañas por evento**
- Vista previa en tiempo real, indicador de posición L/R y botón «Mostrar evento».
- Pestaña 1, contenido y movimiento: variante del contenido (varios iconos por evento), animación (Fija, Movimiento, Tachado) y velocidad.
- Pestaña 2, icono: estilo (Relleno, Tono, Simple), forma (squircle, cuadrado redondeado, cuadrado, círculo, orgánicas) y efecto (Normal, Cristal, Cristal suave, Matiz, Holograma).
- Pestaña 3, color: día y noche independientes, con Monet o color propio.
- Pestaña 4, animación de entrada: Ninguno, Chispas, Radar, Ondulado, Halo, Píxeles, Glyph, Vice, Gemini, Halftone y Outline.
- Los efectos deben dibujarse con recursos propios (formas, sombreadores, canvas), sin reutilizar activos de Material Capsule; nombres como «Gemini» o «Vice» son solo etiquetas de estilo y no usan marcas ni recursos de terceros.

**9. Linux como plataforma de escritorio**
- Capa `platform/linux`, CI en Ubuntu con `cargo clippy` y `svelte-check`, y las funciones de esta fase con sus equivalentes: eventos por D-Bus/udev, perfiles por monitor (Wayland y X11) y apariencia por portal de XDG.
- Brillo por `sysfs`/`ddcutil` y volumen por PipeWire/PulseAudio se tratan en la Fase 3; los atajos globales en Wayland pasan por el portal `GlobalShortcuts`.

- CA:
  - Un perfil guardado para una combinación de resolución y orientación se restaura al volver a ella, en Android y en escritorio.
  - Todos los eventos del catálogo se pueden activar a la vez y se muestran con «Mostrar evento» en la plataforma que los admite; los que no existen en una plataforma constan como tales.
  - Cada evento se edita en las 4 pestañas con vista previa fiel y el resultado se guarda, exporta e importa por JSON sin pérdida.
  - Las animaciones respetan «Disminuir animaciones» y se mantienen a 60 fps en la isla contraída y en la expandida (perfilado, sin verificar).
  - En Linux la isla arranca y se expande al pasar el ratón en al menos una sesión X11 y una Wayland con `layer-shell`; en GNOME/Wayland queda documentada la limitación.

### Fase 3 — Sliders, gestos, atajos, utilidades y personalización total
- **Android:** brillo (`WRITE_SETTINGS`), volumen, intensidad de linterna (`turnOnTorchWithStrengthLevel`, API 33+, con encendido/apagado de respaldo), lanzador con buscador, contactos rápidos y gestor de códigos QR/barras (ZXing, local); gestos de toque, doble toque, pulsación larga, deslizamientos y *scroll-to-top* (con `AccessibilityService.performGlobalAction`/scroll en el nodo).
- **Escritorio:** volumen maestro y por app (WASAPI `IAudioSessionManager2`; CoreAudio en macOS; PipeWire/PulseAudio en Linux), brillo por DDC/CI (`dxva2` en Windows; IOAVService en Apple Silicon; `ddcutil` y `sysfs` en Linux), lanzador de programas y scripts, historial del portapapeles, visor de QR y atajos globales (`tauri-plugin-global-shortcut`) configurables.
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
- Distribución por **GitHub Releases**: APK firmada (flavor `public`), MSIX con certificado de firma, `.dmg` firmado y notarizado (cuenta de Apple Developer de pago, ver Riesgos), AppImage y `.deb` para Linux, y actualizador de Tauri con firma.
- CA: 24 h en reposo con < 1 % de batería atribuible en Android; instaladores firmados que pasan SmartScreen y Gatekeeper.

### Fase 8 — iOS
- Swift + ActivityKit (Dynamic Island en iPhone 14 Pro o posterior) + WidgetKit; `isla-core` vía UniFFI.
- Alcance real: Live Activities de Comidas y de la sincronización con el PC. **No es posible:** controlar la multimedia de otras apps, leer notificaciones ajenas ni ofrecer sliders o superposiciones.
- Las actualizaciones remotas de una Live Activity necesitan APNs, que exige cuenta de desarrollador de pago.
- CA: la Live Activity de Comidas se actualiza por push.

### Backlog — ideas por evaluar (revisión de repos de referencia, 2026-12-19)
Sin fase asignada: se priorizan al planificar cada fase. Fuentes: boring.notch, Atoll, NotchDrop, livebridge, PixelPerch, BrimDeck, fly-island, CodeIsland, ping-island y zebar (todos con más de 1000 estrellas; sin revisar su código). Varios son GPL-3.0: solo se toman las ideas, nunca el código.
- **Android (Fase 2/3):** convertir notificaciones de progreso (taxi, reparto, pedidos) en Live Updates de Android 16+; extraer códigos OTP con copia en un toque; filtro por app y presentación por app; diccionarios de análisis editables y actualizables; pruebas en Nothing, CMF y HyperOS (los fallos conocidos de livebridge).
- **Agentes de IA (Fase 3):** estado de sesiones de Claude Code/Codex en la isla (en marcha, esperando, terminada), aprobar o denegar desde la isla mediante hooks, saltar al terminal exacto, anillos con cuotas restantes y reglas de silencio (horas, carpetas, pantalla bloqueada, ya estás mirando esa sesión).
- **Utilidades (Fase 3):** bandeja de archivos con arrastrar y soltar y borrado automático, historial del portapapeles con búsqueda y favoritos, traducción rápida con atajo global, tareas con temporizador, monitor de CPU/GPU/red, baterías de periféricos y avisos meteorológicos.
- **Multimedia (Fase 2):** letra sincronizada en la isla contraída y ecualizador.
- **Comportamiento (Fase 7):** línea fina sobre ventanas maximizadas, ocultación total hasta apuntar (pantallas OLED), estilos contraídos (notch, cápsula, indicador), orden de módulos arrastrable, avisos a móvil (ntfy, Telegram) solo si estás ausente y reenvío de eventos por webhook.
- **Extensibilidad (tras la Fase 3):** SDK de extensiones por JSON-RPC sobre `isla-core` (como Atoll) o paquetes de widgets HTML con proveedores de datos (como zebar), para terceros.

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
| Linux/Wayland no permite ventanas siempre encima ni posición libre; GNOME no admite `layer-shell` | `gtk-layer-shell` donde exista, XWayland como respaldo y limitación documentada en GNOME; sin verificar |
| Linux: notificaciones ajenas y atajos globales dependen del compositor y del sandbox | D-Bus monitor y portal `GlobalShortcuts`; si no están disponibles, la función se desactiva y se avisa |
| El editor de eventos (11 animaciones, 5 efectos de icono) puede costar CPU o batería | Efectos solo mientras el evento está visible, sin bucles en reposo y desactivados con «Disminuir animaciones» |
| Se pide batería de periféricos tipo AirPods | Solo lo que exponga el estándar de Bluetooth; el resto se descarta salvo verificación |
| WebView2 consume más RAM de la estimada | Medir en la Fase 1; si supera el objetivo, renderizar la isla contraída de forma nativa (Direct2D/Core Animation) |

## Antes de empezar la Fase 0
Comprobar en Context7 las APIs de Tauri 2 (click-through, `always_on_top`, plugins nspanel y global-shortcut), UniFFI y M3 Expressive, y corregir este roadmap si algo cambió.
