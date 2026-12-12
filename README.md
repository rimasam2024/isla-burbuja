# Isla Burbuja

Isla dinámica propia para **Android, Windows y macOS** (iOS en la Fase 8). Muestra música, llamadas, notificaciones, descargas y avisos del sistema en una cápsula que se despliega, con controles y utilidades a mano. Sin muros de pago, sin anuncios y sin límites: todo está desbloqueado.

> Estado actual: **v0.1.0 (en desarrollo, sin publicar)**. Fases 0 a 4 completadas, con puntos aún sin verificar en ejecución real (ver [Estado](#estado)).

## Qué hace hoy

**Isla**
- Estados reposo → mini → compacta → desplegada, sin sondeos ni *wakelocks*.
- Una pestaña por fuente activa (Spotify, YouTube, llamada, notificación, micrófono…), con flechas y deslizamiento animado.
- Temas Material 3 Expressive con color dinámico (Material You en Android, color de acento en escritorio), claro y oscuro.

**Multimedia y eventos**
- Música con carátula, barra de progreso con tiempo transcurrido y total (`h:mm:ss` con horas), salto tocando la barra y controles anterior, pausa y siguiente.
- Notificaciones, llamadas, descargas, batería, Bluetooth, USB, micrófono y cámara en uso.

**Comidas (Fase 4)**
- Tarjetas con tu plan de la PWA de Comidas: «Hoy comes…», «Saca del congelador», «Hoy toca compra» y «Sobras por consumir», con acciones «Comida hecha», «Cena hecha» y «Abrir».
- Alta en dos pasos (dirección de la PWA, luego correo con contraseña o código). Se actualiza en vivo por Realtime; sin sesión o desactivado no hace ninguna llamada. Guía: [docs/comidas.md](docs/comidas.md).

**Utilidades (Fase 3)**
- Escritorio: volumen, brillo y volumen por aplicación; lanzador de programas y scripts; historial del portapapeles; atajos globales configurables; exportar e importar la configuración.
- Android: brillo, volumen, linterna con intensidad, lanzador con contactos, lector y generador de QR, gestos configurables.

## Atajos de escritorio (por defecto)

| Atajo | Tarjeta |
|---|---|
| `Ctrl+Alt+I` | Controles (volumen y brillo) |
| `Ctrl+Alt+L` | Lanzador |
| `Ctrl+Alt+V` | Portapapeles |
| `Ctrl+Alt+O` | Ajustes (cambiar atajos, exportar e importar) |

## Estructura

| Carpeta | Contenido |
|---|---|
| `isla-core` | Núcleo en Rust: protocolo de eventos, motor de la isla, configuración, temas y cliente de Comidas. UniFFI genera los enlaces de Kotlin y Swift. |
| `isla-desktop` | Tauri 2 + Svelte 5. Capa nativa con `windows-rs` (Windows) y FFI/`objc2` (macOS). |
| `isla-android` | Kotlin + Jetpack Compose + Material 3 Expressive. |
| `docs` | [Roadmap técnico](docs/ROADMAP.md) y guías. |

## Compilar

Requisitos: Rust estable, Node.js, y para Android el SDK, NDK y `cargo-ndk`.

```powershell
# Núcleo
cargo test -p isla-core

# Escritorio
cd isla-desktop
npm install
npm run tauri dev

# Android (instala en el dispositivo conectado)
cd isla-android
.\gradlew.bat installDebug
```

Comprobaciones que ejecuta la CI: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test`, `svelte-check` y `assembleDebug`.

## Permisos y requisitos

- **Android:** servicio de accesibilidad (para dibujar la isla), acceso a notificaciones, permiso para modificar ajustes del sistema (brillo), cámara (QR) y contactos (opcional).
- **Windows:** las notificaciones de otras aplicaciones exigen identidad de paquete; ver [docs/notificaciones-windows.md](docs/notificaciones-windows.md).
- **macOS:** no hay API pública para leer notificaciones ajenas; la multimedia depende de adaptadores por las restricciones de macOS 15.4.

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| 0 | Cimientos, protocolo y CI | Hecha |
| 1 | Core, temas y render base | Hecha |
| 2 | Multimedia, notificaciones y eventos | Hecha en Windows y Android; macOS sin verificar |
| 3 | Controles, gestos, atajos y utilidades | Hecha; macOS sin compilar en un Mac |
| 4 | Módulo Comidas | Hecha en escritorio y Android (compila); sin probar con cuenta real ni en móvil |
| 5 | Módulo privado | Pendiente (vive en un repositorio aparte) |
| 6 | Sincronización Android ↔ PC | Pendiente |
| 7 | Optimización y distribución | Pendiente |
| 8 | iOS | Pendiente |

Sin verificar en ejecución real: flujo de Comidas con cuenta real, latencia de Realtime (<2 s), código por correo y la app de Android en un móvil; sliders de escritorio (<50 ms), volumen por aplicación, brillo DDC, todo lo de macOS y la importación en PC de una configuración exportada desde Android.

## Versiones

El historial detallado está en [CHANGELOG.md](CHANGELOG.md). Este README se actualiza al cerrar cada fase: tabla de estado, funciones y versión.

| Versión | Fase | Resumen |
|---|---|---|
| 0.1.0 (sin publicar) | 0 a 4 | Isla con multimedia y eventos, controles, lanzador, portapapeles, atajos, QR, gestos y módulo Comidas |

## Licencia

MIT.
