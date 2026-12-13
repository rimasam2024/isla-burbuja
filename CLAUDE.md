# Isla Burbuja

Isla dinámica propia para Android, Windows, macOS y Linux (iOS en la Fase 8), sin muros de pago. Roadmap completo en [docs/ROADMAP.md](docs/ROADMAP.md).

## Stack
- `isla-core`: Rust (protocolo, scheduler de tarjetas, config, sync, cliente Comidas); UniFFI hacia Kotlin y Swift.
- `isla-desktop`: Tauri 2 + Svelte 5 (TypeScript); capa nativa con windows-rs, objc2 y zbus/gtk-layer-shell (Linux).
- `isla-android`: Kotlin + Jetpack Compose + Material 3 Expressive.

## Reglas
- Español en la documentación, los commits y la UI; el código (nombres) en inglés.
- **No usar el nombre, la marca ni los recursos de Material Capsule.** Solo se inspira en sus funciones.
- Nada de flags «pro», anuncios ni límites: todo desbloqueado.
- Antes de usar una API de Tauri, UniFFI, Compose o del SO, se comprueba en Context7.
- Basado en eventos: sin sondeos continuos ni *wakelocks*.
- Git: `main` estable; una rama `feat/fase-N-nombre` por fase, PR y CHANGELOG. Sin push ni merge sin confirmación.
- Cada fase se cierra cuando se cumplen sus criterios de aceptación, verificados en ejecución real; lo que no se pueda verificar, se dice.
- Al cerrar cada fase se actualiza `README.md` (tabla de estado, funciones, versiones y lo sin verificar) junto con el CHANGELOG, en el mismo PR.
