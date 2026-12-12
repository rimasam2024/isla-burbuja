# Changelog

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar]

### Fase 0 — Cimientos
- `isla-core`: protocolo v1 de eventos (`IslandEvent`, `Card`) con tests de serialización y exposición por UniFFI.
- Escritorio (Tauri 2 + Svelte 5): ventana isla transparente, siempre encima y en click-through; en Windows se expande al pasar el ratón (hook `WH_MOUSE_LL`).
- Android (Kotlin + Compose): llama a `isla-core` vía UniFFI; Gradle compila la biblioteca con cargo-ndk para arm64-v8a y x86_64.
- CI en GitHub Actions: core (fmt, clippy, test), escritorio en Windows y macOS, APK de Android y guarda que busca cadenas del módulo privado.
