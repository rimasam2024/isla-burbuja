# Live Updates de Android — plan de implementación

> **Para agentes:** SUB-SKILL REQUERIDA: usar superpowers:subagent-driven-development o superpowers:executing-plans para ejecutar este plan tarea a tarea. Los pasos usan casillas (`- [ ]`).

**Goal:** Publicar, por cada progreso determinado de otra app, una copia propia con `Notification.ProgressStyle` que Android 16+ pueda promocionar a Live Update, conviviendo con la original.

**Architecture:** Un modelo puro y testeable (`LiveUpdateModel`) decide si hay que publicar y con qué datos. `LiveUpdatePublisher` (solo API 36) publica y cancela. `IslandNotificationListener` lo llama desde la rama de progreso ya existente. Un interruptor en `SharedPreferences` y una pantalla de ajustes lo gobiernan. No se toca `isla-core` (el interruptor es una clave solo de Android).

**Tech Stack:** Kotlin, Android SDK 36, JUnit 4 (tests locales), Compose M3.

**Spec:** `docs/superpowers/specs/2026-12-19-live-updates-android-design.md`

## Global Constraints
- Español en UI, docs y commits; nombres de código en inglés.
- Nada de flags «pro», anuncios ni límites. Sin sondeos ni *wakelocks*; sin servicios nuevos.
- No usar el nombre, marca ni recursos de Material Capsule.
- `compileSdk = 36`; `minSdk = 29` y `targetSdk` sin cambios. Todo el código de API 36 va tras `Build.VERSION.SDK_INT >= 36`.
- Permisos: `android.permission.POST_PROMOTED_NOTIFICATIONS` y `android.permission.POST_NOTIFICATIONS`.
- Canal `live_updates`, importancia mayor que `IMPORTANCE_MIN`. La copia es `ongoing`, con título, sin `RemoteViews`, sin `setColorized(true)` y sin ser resumen de grupo.
- La original nunca se cancela.
- Las APIs de `ProgressStyle`, canal y permisos se comprueban en Context7 (`/websites/developer_android`) antes de escribir el código de las tareas 3 y 5.
- Rama `feat/live-updates-android`; sin push ni merge sin confirmación.

## Review Focus
- Progreso con `max = 0` o `progress > max`: no debe publicar ni lanzar excepción (Tarea 2).
- Notificación de la propia Isla: no debe generar copia (bucle infinito) (Tarea 2).
- Actualizaciones repetidas de la misma notificación: reemplazan la copia, no crean otra (mismo ID) (Tarea 2).
- Permiso de promoción denegado o interruptor apagado: la isla sigue como antes y no se publica nada (Tarea 4).
- Original retirada o progreso al 100 %: la copia desaparece (Tarea 4).

---

### Task 1: Rama, SDK 36, permisos y dependencia de tests

**Files:**
- Modify: `isla-android/app/build.gradle.kts`, `isla-android/app/src/main/AndroidManifest.xml`

- [ ] **Step 1:** Crear la rama `feat/live-updates-android` desde `main`.
- [ ] **Step 2:** En `build.gradle.kts` cambiar `compileSdk = 35` a `36` y añadir `testImplementation("junit:junit:4.13.2")`.
- [ ] **Step 3:** En el manifiesto añadir los dos `uses-permission` de las restricciones globales.
- [ ] **Step 4:** Compilar con `run_in_terminal` (en el Bash de Claude `gradlew` falla; ver memoria): `.\gradlew.bat :app:assemblePublicDebug` en `isla-android`. Esperado: BUILD SUCCESSFUL. Si falta el SDK 36, instalarlo desde el SDK Manager y decirlo.
- [ ] **Step 5:** Commit `chore(android): compileSdk 36 y permisos de Live Updates`.

### Task 2: Modelo puro `LiveUpdateModel`

**Files:**
- Create: `isla-android/app/src/main/java/com/islaburbuja/android/LiveUpdateModel.kt`
- Test: `isla-android/app/src/test/java/com/islaburbuja/android/LiveUpdateModelTest.kt`

**Interfaces:**
- Produces: `data class LiveUpdateSpec(val notificationId: Int, val title: String, val text: String, val progress: Int, val max: Int)` y `fun liveUpdateSpec(key: String, sourcePackage: String, ownPackage: String, title: String, body: String, progress: Int, max: Int): LiveUpdateSpec?`. `notificationId` es `key.hashCode()` y es estable para la misma `key`. Devuelve `null` si `sourcePackage == ownPackage`, `max <= 0`, `progress < 0` o `title.isBlank()`; `progress` se acota a `0..max`.

- [ ] **Step 1:** Escribir los tests: `ignoresOwnPackage`, `ignoresInvalidMax` (`max = 0` y `max = -5`), `ignoresBlankTitle`, `clampsProgressToMax` (progreso 150 sobre 100 → 100), `sameKeyGivesSameId`, `differentKeysGiveDifferentIds`, `mapsFieldsForValidInput`.
- [ ] **Step 2:** Ejecutar `.\gradlew.bat :app:testPublicDebugUnitTest --tests "*LiveUpdateModelTest"` en `run_in_terminal`. Esperado: FAIL (no compila: función sin definir).
- [ ] **Step 3:** Implementar `liveUpdateSpec` y `LiveUpdateSpec` en `LiveUpdateModel.kt`; función pura, sin imports de Android.
- [ ] **Step 4:** Repetir el comando. Esperado: 7 tests PASS.
- [ ] **Step 5:** Commit `feat(android): modelo de Live Updates con tests`.

### Task 3: `LiveUpdatePublisher` (API 36)

**Files:**
- Create: `isla-android/app/src/main/java/com/islaburbuja/android/LiveUpdatePublisher.kt`

**Interfaces:**
- Consumes: `LiveUpdateSpec` (Tarea 2).
- Produces: `object LiveUpdatePublisher` con `fun isAvailable(context: Context): Boolean` (API ≥ 36, `canPostPromotedNotifications()` y `POST_NOTIFICATIONS` concedido en API ≥ 33), `fun publish(context: Context, spec: LiveUpdateSpec, contentIntent: PendingIntent?)` y `fun cancel(context: Context, notificationId: Int)`.

- [ ] **Step 1:** Consultar en Context7 `Notification.ProgressStyle` (segmentos y `setProgress`), `NotificationChannel` y `setRequestPromotedOngoing`; anotar las firmas reales en un comentario breve.
- [ ] **Step 2:** Implementar `isAvailable`, `publish` (crea el canal `live_updates` si no existe; construye la copia según las restricciones globales; ID = `spec.notificationId`; pequeño icono propio ya existente en `res`) y `cancel`. Todo lo de API 36 bajo `@RequiresApi(36)` o comprobación de versión; en versiones menores `isAvailable` devuelve `false` y el resto no hace nada.
- [ ] **Step 3:** Compilar (`:app:assemblePublicDebug`). Esperado: BUILD SUCCESSFUL.
- [ ] **Step 4:** Commit `feat(android): publicador de Live Updates`.

### Task 4: Interruptor y conexión con el listener

**Files:**
- Create: `isla-android/app/src/main/java/com/islaburbuja/android/LiveUpdatePrefs.kt`
- Modify: `isla-android/app/src/main/java/com/islaburbuja/android/IslandNotificationListener.kt`

**Interfaces:**
- Produces: `object LiveUpdatePrefs { fun isEnabled(context: Context): Boolean; fun setEnabled(context: Context, enabled: Boolean) }` sobre `SharedPreferences` (`live_updates`, clave `enabled`, por defecto `true`).

- [ ] **Step 1:** Implementar `LiveUpdatePrefs`.
- [ ] **Step 2:** En la rama `determinate` de `onNotificationPosted`, tras el `emit("progress", …)`: si `LiveUpdatePrefs.isEnabled(this) && LiveUpdatePublisher.isAvailable(this)`, construir `liveUpdateSpec(sbn.key, sbn.packageName, packageName, label, body, progress, max)` y, si no es `null`, llamar a `publish` con `n.contentIntent`; si `progress >= max`, llamar a `cancel` en su lugar.
- [ ] **Step 3:** En `onNotificationRemoved`, llamar a `LiveUpdatePublisher.cancel(this, sbn.key.hashCode())` solo si `isAvailable`. No se cancela nada de otras apps: solo el ID derivado de `sbn.key` en el canal de Isla.
- [ ] **Step 4:** Compilar y ejecutar toda la suite local `:app:testPublicDebugUnitTest`. Esperado: BUILD SUCCESSFUL, tests PASS.
- [ ] **Step 5:** Commit `feat(android): el listener publica Live Updates`.

### Task 5: Pantalla de ajustes

**Files:**
- Modify: `isla-android/app/src/main/java/com/islaburbuja/android/SettingsScreens.kt` (entrada nueva en `SETTINGS_SECTIONS`: id `liveupdates`, título «Live Updates»), `isla-android/app/src/main/java/com/islaburbuja/android/MainActivity.kt` (rama `"liveupdates" ->` en el `when`)
- Create: `isla-android/app/src/main/java/com/islaburbuja/android/LiveUpdatesSettings.kt`

**Interfaces:**
- Consumes: `LiveUpdatePrefs`, `LiveUpdatePublisher.isAvailable`.
- Produces: `@Composable fun LiveUpdatesSettings()`.

- [ ] **Step 1:** Implementar la pantalla siguiendo el estilo de `HapticsSettings`: interruptor global; estado («Disponible», «Requiere Android 16», «Permiso de promoción no concedido», «Falta permiso de notificaciones»); botón para pedir `POST_NOTIFICATIONS` (API ≥ 33); botón que abre `Settings.ACTION_APP_NOTIFICATION_PROMOTION_SETTINGS` con el paquete de la app; botón «Probar» que publica una copia de prueba con progreso 40 %.
- [ ] **Step 2:** Registrar la sección y la rama en `MainActivity`.
- [ ] **Step 3:** Compilar. Esperado: BUILD SUCCESSFUL.
- [ ] **Step 4:** Commit `feat(android): ajustes de Live Updates`.

### Task 6: Verificación en dispositivo y documentación

**Files:**
- Modify: `CHANGELOG.md`, `README.md`

- [ ] **Step 1:** En un emulador o móvil con Android 16: instalar, activar el permiso de promoción, pulsar «Probar» y, con una app real con progreso (o `adb shell cmd notification post` con progreso), comprobar el chip en la barra de estado, la actualización y la retirada al 100 % o al descartar la original. Anotar lo observado; lo que no se pueda probar consta como sin verificar.
- [ ] **Step 2:** `CHANGELOG.md` en `[Sin publicar]` y `README.md` (tabla de estado, funciones, versiones, sin verificar: Nothing/CMF/HyperOS y promoción real si no se pudo probar), en el mismo PR.
- [ ] **Step 3:** Commit `docs: Live Updates de Android`. Preguntar antes de push y PR.
