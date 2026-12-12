# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar]

### Fase 2 — Multimedia, notificaciones y eventos (solo Windows, parcial)
- Escritorio (Windows): multimedia por SMTC con eventos (Spotify, navegador, VLC): carátula, seekbar con salto, anterior/play-pausa/siguiente y tiempo extrapolado solo mientras la tarjeta está visible. Los eventos repetidos de SMTC se deduplican.
- Escritorio (Windows): eventos de sistema sin sondeo: batería y carga (`Battery.ReportUpdated`), micrófono y cámara en uso (`ConsentStore` con `RegNotifyChangeKeyValue`), Bluetooth y USB (`DeviceWatcher`) y progreso de descargas (`.crdownload`/`.part` en Descargas, con `notify`).
- Punto único `ingest()` para que las fuentes nativas entreguen eventos al motor; comando `media_control`. La ventana de la isla pasa de 160 a 200 px de alto.
- Corrección: el área de hover se calculaba antes de crear el estado del hook y quedaba a cero.
- Revisión (Codex, estática, Gemini no respondió): WinRT inicializado en los hilos de trabajo, aritmética saturada y limpieza de listeners de Svelte.
- Sin hacer: Android, macOS y notificaciones de Windows (requieren identidad de paquete MSIX).
- Sin verificar en ejecución: tarjeta de auriculares en menos de 1 s, USB, micrófono/cámara, batería y descargas (el progreso queda en 0 %: el navegador no expone el tamaño total), y navegador y VLC. Comprobado en ejecución: Spotify (detección, despliegue y controles).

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
