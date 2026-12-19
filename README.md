# Isla Burbuja

Isla dinámica propia para **Android, Windows, macOS y Linux** (iOS en la Fase 8). Muestra música, llamadas, notificaciones, descargas y avisos del sistema en una cápsula que se despliega, con controles y utilidades a mano. Sin muros de pago, sin anuncios y sin límites: todo está desbloqueado.

> Estado actual: **v0.1.3 de Windows y Android (en desarrollo)**. Fases 0 a 4 completadas, con puntos aún sin verificar en ejecución real (ver [Estado](#estado)).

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
- Android 16+: **Live Updates**. El progreso de otras apps (viajes, pedidos, descargas) se copia como notificación propia con `ProgressStyle` para que Android la promocione (chip en la barra de estado y pantalla de bloqueo); la original no se toca. Se activa y prueba en Ajustes → Live Updates.

## Pendiente de implementar (Fase 2b)

Detalle y criterios de aceptación en el [Roadmap](docs/ROADMAP.md#fase-2b--personalización-total-y-catálogo-completo-de-eventos).
- *Hecho:* esquema JSON versionado, perfiles por pantalla, apariencia (día/noche, borde, sombra, glow, degradado, efecto al tocar) y animaciones (fruta/robot, rebote, duración, «Disminuir animaciones»), en Android y escritorio.
- **Vista previa en vivo** con botón «Animar» en los ajustes.
- **Visibilidad por aplicación**: hecha en Android (sin probar en móvil); falta la regla por proceso en escritorio y ocultar a pantalla completa. Hápticos de Android hechos, sin probar en móvil.
- **Eventos de sistema que faltan:** hotspot, VPN, auriculares, modo de sonido, No molestar, brillo adaptativo, tema oscuro, giro automático, batería baja con umbral y batería de periféricos.
- **Editor de 4 pestañas por evento** (*hecho el editor que guarda la configuración; el motor ya respeta activado/desactivado y el umbral de batería; el color y el icono ya se aplican a la cápsula; falta lado, movimiento y animación de entrada, la vista previa y detectar los eventos nuevos*): contenido y movimiento, icono (estilo, forma, efecto), color día/noche y 11 animaciones de entrada.
- **Linux:** capa nativa, CI y empaquetado (AppImage y `.deb`).
- **Aún sin conectar en Android:** controles de reproducción en la interfaz, respuesta rápida (`RemoteInput`) y tests.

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
| `isla-desktop` | Tauri 2 + Svelte 5. Capa nativa con `windows-rs` (Windows), FFI/`objc2` (macOS) y `zbus`/netlink (Linux: batería, multimedia, USB y ventana `layer-shell`; ver estado en «Linux»). |
| `isla-android` | Kotlin + Jetpack Compose + Material 3 Expressive. |
| `docs` | [Roadmap técnico](docs/ROADMAP.md) y guías. |

## Instalar en el PC (Windows)

1. Ejecuta `.\tools\instalar-pc.ps1`: compila y abre el instalador `dist\IslaBurbuja-Setup.exe` (también se puede copiar a otro PC; `-SoloExe` solo lo genera).
2. Si Windows muestra «Windows protegió su PC» (SmartScreen, porque el instalador no está firmado): «Más información» → «Ejecutar de todas formas».
3. Pulsa «Siguiente» hasta terminar: se instala por usuario, sin administrador, y crea acceso directo en el menú Inicio.
4. La primera vez que se abre, la app se registra sola para iniciarse con Windows. Para quitarlo: Configuración → Aplicaciones → Inicio.

**Inicio automático en el móvil:** el servicio de accesibilidad de Android arranca solo al encender el móvil una vez activado; si no está activo, un receptor de arranque levanta la superposición de respaldo (si diste el permiso).

## Instalar en el móvil (Android)

1. Descarga `IslaBurbuja.apk` de la última [Release](https://github.com/rimasam2024/isla-burbuja/releases) desde el propio móvil.
2. Ábrelo; si Android lo pide, permite «instalar apps de esta fuente» al navegador o gestor de archivos que lo abrió.
   - **Play Protect** mostrará «App bloqueada» porque la APK no viene de Play Store: pulsa «Más detalles» → «Instalar de todos modos». Si no hay esa opción, desactiva temporalmente «Analizar aplicaciones con Play Protect» (Play Store → tu foto → Play Protect → ⚙).
3. **Android 13 o superior:** los permisos de accesibilidad y de notificaciones salen bloqueados al instalar fuera de una tienda. Ve a Ajustes → Aplicaciones → Isla Burbuja → menú ⋮ → «Permitir ajustes restringidos».
4. Abre Isla Burbuja y activa el servicio de accesibilidad, el acceso a notificaciones y el permiso de superposición que te pida la app.

La app no se actualiza sola: instala la APK nueva encima de la anterior (todas se firman con la misma clave, así que se conservan los ajustes). Requiere Android 10 o superior y un procesador de 64 bits.

Para generar la APK firmada desde el código: `.\tools\instalar-android.ps1` (con `-SoloApk` no instala; la deja en `dist/IslaBurbuja.apk`).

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
- **Linux (en curso):** batería (UPower), multimedia (MPRIS), USB (uevents del kernel), Bluetooth (BlueZ), notificaciones ajenas (monitor de D-Bus), volumen (`pactl`/`wpctl`), volumen por aplicación (`pactl`), brillo (backlight por logind o sysfs y monitores externos por DDC con `ddcutil`) y ventana `layer-shell` (se carga `libgtk-layer-shell` en ejecución; sin ella o en GNOME es una ventana normal). Compilado, con clippy y tests en Ubuntu 24.04 (Docker); arrancado en sway sin pantalla, donde pide la superficie y se centra. En X11 (Xvfb) el hover y la región de entrada funcionan; Bluetooth y notificaciones probados contra buses D-Bus reales con servicios simulados (las notificaciones no traen id de servidor ni cierre). Volumen y volumen por aplicación probados contra PulseAudio real; DDC probado con un `ddcutil` simulado. Sin verificar: PipeWire (`wpctl`), brillo por logind, DDC con un monitor real, ratón en Wayland, GNOME real y hardware real (UPower, MPRIS, BlueZ). Lo demás sigue planificado: en Wayland la isla necesita `wlr-layer-shell` (Hyprland, Sway, KDE); GNOME no lo admite y usará XWayland. Notificaciones ajenas y atajos globales dependen del compositor y del sandbox.

## Estado

| Fase | Contenido | Estado |
|---|---|---|
| 0 | Cimientos, protocolo y CI | Hecha |
| 1 | Core, temas y render base | Hecha |
| 2 | Multimedia, notificaciones y eventos | Hecha en Windows y Android; macOS sin verificar |
| 3 | Controles, gestos, atajos y utilidades | Hecha; macOS sin compilar en un Mac |
| 4 | Módulo Comidas | Hecha en escritorio y Android (compila); sin probar con cuenta real ni en móvil |
| Live Updates (Android) | Progreso de otras apps como Live Update (backlog de la Fase 2/3) | Compila y la pantalla de ajustes funciona en un emulador Android 16.0; la promoción real, sin verificar |
| 2b | Personalización total, catálogo completo de eventos y Linux | En curso: esquema, perfiles, apariencia y animaciones hechos (sin probar en dispositivo) |
| 5 | — | Descartada |
| 6 | Sincronización Android ↔ PC | Pendiente |
| 7 | Optimización y distribución | Pendiente |
| 8 | iOS | Pendiente |

Sin verificar en ejecución real: Live Updates (el emulador Android 16.0 no incluye la promoción, hace falta Android 16 QPR2 o posterior; tampoco se probó con una app real que publique progreso ni en Nothing, CMF o HyperOS); rediseño, temas y retoque de multimedia y Ajustes del escritorio en la ventana real de Tauri, en tema claro y con colores propios; flujo de Comidas con cuenta real, latencia de Realtime (<2 s), código por correo y la app de Android en un móvil; sliders de escritorio (<50 ms), volumen por aplicación y brillo DDC en Linux con hardware real, todo lo de macOS y la importación en PC de una configuración exportada desde Android.

## Versiones

El historial detallado está en [CHANGELOG.md](CHANGELOG.md). Este README se actualiza al cerrar cada fase: tabla de estado, funciones y versión.

| Versión | Fase | Resumen |
|---|---|---|
| 0.1.4 (escritorio) | 2b | Retoque visual de la tarjeta multimedia (ecualizador, carátula en pausa) y de los paneles de Ajustes, en Windows y Linux |
| 0.1.3 | 2b | Modos de superficie (opaco, translúcido, transparente) y temas de color en Android |
| 0.1.2 (Windows) | 2b | Rediseño visual del escritorio, panel de temas y color de los botones y animación de despliegue corregida |
| 0.1.0 (sin publicar) | 0 a 4 | Isla con multimedia y eventos, controles, lanzador, portapapeles, atajos, QR, gestos y módulo Comidas |

## Licencia

MIT.
