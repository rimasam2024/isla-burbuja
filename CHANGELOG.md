# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar]

### Fase 2 — Multimedia, notificaciones y eventos (solo Windows, parcial)
- Escritorio (Windows): multimedia por SMTC con eventos y sin sondeo. Cada aplicación con sesión (Spotify, Opera, Chrome, Edge…) es su propia tarjeta, con nombre legible, carátula, seekbar con salto, anterior/play-pausa/siguiente que actúan sobre la app mostrada y tiempo extrapolado solo mientras la tarjeta está visible. Los eventos repetidos de SMTC se deduplican.
- Carátulas: se guardan por aplicación y la interfaz las pide al cargar (el evento podía llegar antes que ella). Al cambiar de tema se vuelven a comprobar a los 0,9 s y a los 2,5 s, porque los navegadores publican el título antes que la imagen (a veces con la del vídeo anterior).
- Escritorio (Windows): eventos de sistema sin sondeo: batería y carga (`Battery.ReportUpdated`), micrófono y cámara en uso (`ConsentStore` con `RegNotifyChangeKeyValue`), Bluetooth y USB (`DeviceWatcher`) y progreso de descargas (`.crdownload`/`.part` en Descargas, con `notify`).
- Isla: una pestaña por fuente activa (Spotify, Opera, Micro…) con flechas laterales para recorrerlas y animación de deslizamiento al cambiar. `TabEntry` y `tabs` en `IslandSnapshot`; `Engine::select`, y `UserInput::Next`/`Previous` en orden de pestañas.
- Motor: un aviso de sistema temporal (USB, Bluetooth, batería) se ve sobre la multimedia durante `system_ms` y luego vuelve la música; micrófono y cámara no caducan mientras sigan en uso. Textos de aviso legibles («Bluetooth conectado», «Batería 42 %»).
- Escritorio: punto único `ingest()` para las fuentes nativas y comandos `media_control`, `island_select` y `get_artworks`. La ventana de la isla pasa de 160 a 200 px de alto. Desplegada, un clic fuera de los botones ya no la contrae (solo al sacar el ratón).
- Correcciones: el área de hover se calculaba antes de crear el estado del hook y quedaba a cero; la cápsula invisible tapaba las pestañas centrales; WinRT se inicializa en los hilos de trabajo; aritmética saturada y limpieza de listeners de Svelte.
- Revisión: Gemini no respondió (503) y la hizo Codex en modo solo lectura; los hallazgos verificados se aplicaron.
- Sin hacer: Android, macOS y notificaciones de Windows (requieren identidad de paquete MSIX).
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
