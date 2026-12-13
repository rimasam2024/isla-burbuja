# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar]

## [0.1.1] — Windows

Instalador de Windows con el slider de volumen en la tarjeta de multimedia, el selector de pantalla en Ajustes y el arreglo de los atajos globales (un atajo ocupado ya no deja sin registrar los demás). El resto de cambios de la Fase 2b sigue en la sección siguiente.

### Fase 2b — Esquema de personalización (en curso)

- Escritorio: selector de pantalla en Ajustes (solo con más de un monitor): el botón «Pantalla» alterna entre la principal y cada monitor, guarda `desktop.monitor`/`monitor_name` y recoloca la isla con la posición de ese monitor. Reutiliza `list_monitors` y `set_config`, que ya existían en el backend. Verificado en Windows con dos monitores.

- Escritorio: la tarjeta de multimedia (YouTube, Spotify…) tiene un slider de volumen del sistema junto al nombre de la app (reutiliza `get_levels`/`set_level`). Probado a mano por el usuario en Windows.

- Inicio automático: el escritorio se registra para iniciar con el sistema la primera vez que se abre (`tauri-plugin-autostart`, verificado en Windows), y Android añade `BootReceiver` (arranque y actualización) para la superposición de respaldo; el servicio de accesibilidad ya arrancaba solo. Instalador de Windows (NSIS por usuario, sin administrador) con `tools/instalar-pc.ps1`. Sin verificar: instalación completa con el `.exe` y el arranque tras reiniciar el móvil.

- Android: botones del transporte multimedia dibujados (círculo principal de play/pausa con animación al pulsar, anterior/siguiente tonales), botón de enviar respuesta y accesos inferiores en forma de píldora; el progreso usa un punto en lugar de una flecha. Corregido: la isla no reaparecía al desbloquear hasta el siguiente evento (`USER_PRESENT` llega antes de que `isKeyguardLocked` cambie). Instalación: `tools/instalar-android.ps1` compila una APK release firmada con clave propia (`keystore.properties`, fuera de git) y la instala por adb; guía en el README. Sin verificar: instalación desde Releases en otros móviles.

- Hora y fecha: en Android, un toque en la isla en reposo abre la tarjeta de hora y fecha; en escritorio, hora en la cápsula, tarjeta con el atajo `Ctrl+Alt+H` y panel «Siempre visible…».

- Android: ajustes divididos en pantallas por secciones, con guardado automático; posición y tamaño simplificados (orientación, botones −/+ y restablecer); sección «Siempre visible» (hora, fecha y accesos de la barra inferior, `pinned` en el esquema); se quitan las flechas de la barra de pestañas y se ignoran los progresos sin porcentaje (ya no sale «0 %» sin nombre).
- `isla-core`: esquema de configuración v2 en `schema.rs` con perfiles por pantalla (`ProfileKey`: plataforma, monitor, resolución, orientación y escala), apariencia día/noche (fondo, borde, sombra, degradado, glow, efecto al tocar), animaciones (fruta/robot, rebote, duración, «Disminuir animaciones»), hápticos, visibilidad (pantalla de bloqueo, pantalla completa y apps ocultas) y catálogo de 31 eventos con su editor de 4 pestañas (contenido, icono, color y animación de entrada).
- Migración v1 → v2: la calibración de Android (`portrait`/`landscape`) se copia a dos perfiles sin resolución concreta; los campos antiguos se mantienen hasta que las interfaces lean los perfiles.
- `profile_resolve` (perfil exacto o derivado del más parecido, sin guardarlo), `profile_upsert` y `event_catalog_default`, expuestos por UniFFI. Validación de rangos, claves repetidas y límites.
- Tests: `tests/schema.rs` (12) y ajuste de `tests/config.rs` a la versión actual.
- Android: lee y escribe los perfiles (`Profiles.kt`). La isla y la calibración vertical y horizontal usan el perfil de la resolución y orientación actuales (el exacto o uno derivado del más parecido); los campos antiguos `android.portrait`/`landscape` quedan sin uso. Compila con `assembleDebug`.
- Escritorio: la posición de la isla sale del perfil del monitor (nombre, resolución, orientación y escala); un monitor sin perfil hereda el más parecido. Mientras no exista ningún perfil de escritorio se usan los campos antiguos `desktop.offset_x/y`. Comandos `get_island_offset` y `set_island_offset` y flechas de posición en la tarjeta de Ajustes (`desktop_offsets` y `set_desktop_offsets` en `isla-core`, con 6 tests).
- Apariencia y animaciones: `look.rs` en `isla-core` (`animation_spring`, `animated_motion`, `css_look`, 8 tests). Estilo fruta/robot, rebote, duración y «Disminuir animaciones» modifican los resortes M3; el fondo por defecto sigue al tema.
- Android: `IslandLook` aplica fondo día/noche (Monet o propio, con opacidad), borde, sombra, glow, degradado del recorte y efecto al tocar (velo, pulso o luz) y las animaciones; ajustes en `LookSettings`. Compila con `assembleDebug`.
- Escritorio: variables `--ib-*` en la hoja del tema y panel «Apariencia y animaciones…» en Ajustes (fondo, borde, sombra, glow, estilo, rebote, duración). Sin efecto al tocar ni degradado del recorte en escritorio. La sombra y el borde por defecto cambian ligeramente respecto a antes.
- Revisión de Gemini: se corrigió el glow, que usaba un radio fijo en lugar del contorno real de la forma.
- Editor de 4 pestañas por evento (contenido, icono, color, entrada) en Android (`EventsSettings.kt`) y en el escritorio (panel «Eventos…»): guarda en `config.events`; todavía no hay vista previa ni «Mostrar evento», y la detección y la entrada animada de cada evento no están conectadas al editor.
- Eventos conectados al motor: `Engine::set_events` filtra los cambios del sistema. Un evento desactivado no se muestra y la batería solo avisa por debajo de su umbral (por defecto 5 %; antes mostraba la tarjeta en cada cambio de nivel). Las tarjetas de sistema llevan su aspecto (`DisplayItem.look`) y el icono muestra el color de día/noche, estilo, forma y efecto configurados (Android: cápsula y mini cápsula; escritorio: cápsula compacta; el resto de estilos de Android y el servicio de respaldo, no). Las 10 animaciones de entrada (chispas, radar, ondas, halo, píxeles, glifo, Vice, Gemini, semitono, contorno) se dibujan al llegar el evento: en Android sobre cualquier estilo de isla (`EntryEffect.kt`; respeta «Disminuir animaciones» y la duración) y en el escritorio sobre la cápsula compacta (CSS; respeta `prefers-reduced-motion`, no la duración configurada). Botón «Animar» en el editor de eventos (Android y escritorio): dispara el evento de ejemplo (`event_sample`) por el camino real, con su aspecto y su animación; si el evento está desactivado avisa. Sigue sin aplicarse lado ni movimiento, y la batería de periféricos aún no se detecta.
- Detección en Android de punto de acceso, VPN, auriculares, modo de sonido, No molestar, brillo adaptativo, tema oscuro y giro automático (`SystemWatchers.kt`, por eventos, sin sondeos; se registra con la actividad, como el resto de receptores). 8 tipos nuevos en `SystemKind`. El punto de acceso usa una difusión no documentada (`WIFI_AP_STATE_CHANGED`). Sin verificar en un dispositivo; el escritorio no detecta estos eventos todavía.
- Hápticos de Android (`Haptics.kt`, `HapticsSettings.kt`): intensidad No/Suave/Media/Fuerte (`VibrationEffect.createPredefined`: tick, click, heavy click) e interruptores para abrir y cerrar, gestos y «En la app» (toque en los ajustes). Permiso nuevo `VIBRATE`. La API no se pudo contrastar en Context7 (no devolvió su documentación). El botón «Animar» de Android guarda antes la configuración para que la vista previa refleje los cambios.
- Visibilidad en Android (`VisibilitySettings.kt`, `LockScreenGuard.kt`, `island_visible` en el núcleo): interruptor de la pantalla de bloqueo (por defecto no, como hasta ahora) y lista de apps instaladas para ocultar la isla en ellas. La app en primer plano se sabe por el servicio de accesibilidad (`TYPE_WINDOW_STATE_CHANGED`), sin sondeos; el servicio de respaldo solo aplica lo de la pantalla de bloqueo. Cambio: `lock_screen` pasa a valer `false` por defecto.
- Sin hacer: ocultar a pantalla completa (`hide_fullscreen`, sin implementar en Android) y la visibilidad por proceso en escritorio. Sin verificar: la vibración en un móvil real y las vistas previas. Sin verificar: el aspecto de la apariencia y el glow (`setShadowLayer`) en un móvil, el panel de escritorio en ejecución, los perfiles del escritorio (varios monitores, cambio de monitor) y en un móvil real (rotación, cambio de resolución o de tamaño de pantalla) y tests de Android.

### Fase 4 — Módulo Comidas (escritorio y Android)
- `isla-core`: cliente de Comidas (`comidas_net`): Supabase Auth con contraseña u OTP por correo (`/auth/v1/otp` + `/verify`), renovación del token, lectura por PostgREST (casa, planes, sobras) y suscripción Realtime (Phoenix v1) con reconexión. La URL del proyecto y la clave publicable son configurables. TLS con rustls/ring.
- `isla-core`: generación de tarjetas (`comidas`): «Hoy comes…», «Saca del congelador» (la víspera), «Hoy toca compra» (el día de la compra de la casa) y «Sobras por consumir». Tests de fechas y tarjetas.
- Alta en dos pasos: se escribe la dirección de la PWA y la isla descubre la URL de Supabase y la clave leyendo su `config.js` (`discover`, con test del análisis); después, correo y contraseña o código. Ajustes manuales en «Avanzado».
- Escritorio: sesión guardada en el almacén seguro del sistema (Credential Manager / Llavero), sincronización al arrancar, a medianoche y en cada cambio en vivo; tarjetas con acciones «Comida hecha», «Cena hecha» (registra en `cooked_log`) y «Abrir» (abre la PWA). Panel «Comidas…» en Ajustes. Con el módulo desactivado o sin sesión no hay llamadas de red.
- Sin verificar: flujo completo con una cuenta real (solo se probó el rechazo de credenciales y la conexión TLS), latencia < 2 s de Realtime, el código OTP (requiere que la plantilla de correo de Supabase incluya `{{ .Token }}`), macOS y Android.
- Android: puente UniFFI (`ComidasHub`, `comidas_discover`) y pantalla «Conectar con Comidas» con el mismo alta en dos pasos; sesión cifrada con el Android Keystore; las tarjetas se refrescan por eventos (cambios en vivo y cambio de fecha), con botones de acción en la isla desplegada. Permiso `INTERNET` añadido. Compila (`assembleDebug`, con rustls/ring para arm64 y x86_64); sin probar en dispositivo. La isla de reserva (`FallbackOverlayService`) aún no muestra Comidas.
- Docs: README actualizado (estado, funciones y versión) y guía en `docs/comidas.md`.
- Decisiones: el inicio de sesión es por OTP o contraseña, por lo que no hace falta el deep link `islaburbuja://auth` (el roadmap lo planteaba como alternativa, no como requisito). «Añadir a la lista» no se implementa: la lista de la compra de la PWA se calcula a partir del plan y no tiene tabla de ítems sueltos; haría falta un cambio en la PWA.

### Fase 3 — Controles, lanzador, portapapeles y atajos
- Escritorio (Windows): sliders de volumen general, brillo (DDC) y volumen por aplicación (`IAudioSessionManager2`); tarjeta de controles con `Ctrl+Alt+I`.
- Escritorio: lanzador de programas y scripts con buscador y selector de archivos del sistema (los no ejecutables se abren con `cmd /C start`, arregla el error 193) y portapapeles con historial, fijados y escucha por `AddClipboardFormatListener`, sin sondeo. Las utilidades van siempre al final de las pestañas, con Ajustes la primera de ellas; todas las tarjetas miden lo mismo y las listas largas se desplazan con la rueda o una barra.
- Atajos globales configurables (`ShortcutsConfig`, con validación de formato y duplicados) y tarjeta de Ajustes con captura de atajo y exportar/importar la configuración (`export_config`, `import_config`). Una configuración exportada desde Android se importa en PC (comprobado con tests del core, no en ejecución).
- Escritorio (macOS): volumen con CoreAudio y brillo de la pantalla integrada con `DisplayServices` (framework privado cargado con `dlopen`). Escrito sin Mac: sin compilar ni probar; los monitores externos (DDC por IOAVService) y el volumen por aplicación no están.
- Escritorio: el reloj de la tarjeta multimedia muestra `h:mm:ss` pasada la hora, en lugar de minutos acumulados.
- Android: controles (brillo, volumen, linterna con intensidad), lanzador con contactos favoritos y gestor de códigos QR (escáner ZXing en vertical y generador) en `UtilitiesActivity`; la isla desplegada tiene una barra con Linterna, QR, Controles y Apps.
- Android: gestos configurables (`GesturesConfig`, con acciones validadas), un toque despliega la isla, tocar o deslizar fuera la cierra y un segundo toque abre la app de origen. Con varias fuentes, pestañas con flechas y deslizamiento animado.
- Android: multimedia fiable: una `MediaController.Callback` por sesión, sin duplicados por notificaciones multimedia, sin cierres entre vídeos (el motor mantiene la tarjeta desplegada), barra de progreso con tiempo transcurrido y total (`h:mm:ss` con horas) y salto tocando la barra.
- Android: la isla se oculta en la pantalla de bloqueo (`LockScreenGuard`).
- Verificado en ejecución (por el propietario): lanzador, portapapeles en vivo y funciones de Android. Sin verificar: sliders de PC en tiempo <50 ms, volumen por aplicación, brillo DDC, QR en vertical y macOS.

### Fase 2 — Multimedia, notificaciones y eventos (solo Windows, parcial)
- Escritorio (Windows): multimedia por SMTC con eventos y sin sondeo. Cada aplicación con sesión (Spotify, Opera, Chrome, Edge…) es su propia tarjeta, con nombre legible, carátula, seekbar con salto, anterior/play-pausa/siguiente que actúan sobre la app mostrada y tiempo extrapolado solo mientras la tarjeta está visible. Los eventos repetidos de SMTC se deduplican.
- Carátulas: se guardan por aplicación y la interfaz las pide al cargar (el evento podía llegar antes que ella). Al cambiar de tema se vuelven a comprobar a los 0,9 s y a los 2,5 s, porque los navegadores publican el título antes que la imagen (a veces con la del vídeo anterior).
- Escritorio (Windows): eventos de sistema sin sondeo: batería y carga (`Battery.ReportUpdated`), micrófono y cámara en uso (`ConsentStore` con `RegNotifyChangeKeyValue`), Bluetooth y USB (`DeviceWatcher`) y progreso de descargas (`.crdownload`/`.part` en Descargas, con `notify`).
- Isla: una pestaña por fuente activa (Spotify, Opera, Micro…) con flechas laterales para recorrerlas y animación de deslizamiento al cambiar. `TabEntry` y `tabs` en `IslandSnapshot`; `Engine::select`, y `UserInput::Next`/`Previous` en orden de pestañas.
- Motor: un aviso de sistema temporal (USB, Bluetooth, batería) se ve sobre la multimedia durante `system_ms` y luego vuelve la música; micrófono y cámara no caducan mientras sigan en uso. Textos de aviso legibles («Bluetooth conectado», «Batería 42 %»).
- Escritorio: punto único `ingest()` para las fuentes nativas y comandos `media_control`, `island_select` y `get_artworks`. La ventana de la isla pasa de 160 a 200 px de alto. Desplegada, un clic fuera de los botones ya no la contrae (solo al sacar el ratón).
- Correcciones: el área de hover se calculaba antes de crear el estado del hook y quedaba a cero; la cápsula invisible tapaba las pestañas centrales; WinRT se inicializa en los hilos de trabajo; aritmética saturada y limpieza de listeners de Svelte.
- Revisión: Gemini no respondió (503) y la hizo Codex en modo solo lectura; los hallazgos verificados se aplicaron.
- Escritorio (Windows): notificaciones con `UserNotificationListener` (exige identidad de paquete: manifiesto *sparse*, script `register-sparse.ps1` y guía en `docs/notificaciones-windows.md`). Si no hay identidad o se deniega el acceso, no hace nada.
- Escritorio (macOS): batería (IOPowerSources), USB (IOKit), micrófono (CoreAudio) y multimedia por adaptador de Music y Spotify, todo sin sondeo. Escrito sin Mac: solo se comprobaron tipos y sintaxis.
- Android: `NotificationListenerService` (multimedia, notificaciones, llamadas y progreso de descargas) y receptor de eventos del sistema sin sondeo. Compila con `assembleDebug`.
- Sin hacer: controles de reproducción y respuesta rápida (`RemoteInput`) conectados a la interfaz de Android, y tests de Android.
- Sin verificar en ejecución: Android, macOS (ni siquiera `cargo check` completo) y el registro del paquete de notificaciones de Windows.
- Verificado en ejecución (por el propietario): Spotify y Opera (detección, carátula, pestañas, animación y controles) y la pestaña de micrófono. VLC 3 no aparece: no publica en SMTC, solo VLC 4.
- Sin verificar en ejecución: tarjeta de auriculares en menos de 1 s, USB, cámara, batería y descargas (el progreso queda en 0 %: el navegador no expone el tamaño total).

### Fase 1 — Core, temas M3 Expressive y render base
- `isla-core`: motor de la isla (scheduler por categorías, máquina de estados reposo → mini → compacta → expandida, sin sondeos), config JSON versionada con migraciones y tokens de tema (roles de color M3 con `material-colors`, resortes M3 y exportación a CSS).
- Escritorio: elección de monitor y escalado por DPI, tema en caliente con el color de acento de Windows, temporizador de un solo hilo y render de los cuatro modos.
- Android: superposición con `AccessibilityService` (respaldo `TYPE_APPLICATION_OVERLAY`), estilos cápsula, mini-cápsula, Circles y Arcs, Material You y calibración por orientación con vista previa.
- Gradle regenera los bindings de UniFFI cuando cambia `isla-core`.
- Sin verificar: animaciones a 60/120 fps, comportamiento en un móvil real, hover y cambio de monitor en ejecución, y macOS (color de acento pendiente).

### Fase 0 — Cimientos
- `isla-core`: protocolo v1 de eventos (`IslandEvent`, `Card`) con tests de serialización y exposición por UniFFI.
- Escritorio (Tauri 2 + Svelte 5): ventana isla transparente, siempre encima y en click-through; en Windows se expande al pasar el ratón (hook `WH_MOUSE_LL`).
- Android (Kotlin + Compose): llama a `isla-core` vía UniFFI; Gradle compila la biblioteca con cargo-ndk para arm64-v8a y x86_64.
- CI en GitHub Actions: core (fmt, clippy, test), escritorio en Windows y macOS, APK de Android y guarda que busca cadenas del módulo privado.
