# Live Updates de Android (diseño corto)

## Intención
Mostrar el progreso de otras apps (taxi, reparto, pedidos) como Live Update de Android 16+ (chip en la barra de estado y pantalla de bloqueo), sin abrir la app de origen. Origen: backlog del ROADMAP (Fase 2/3).

## Objetivos / no objetivos
- Objetivo: por cada notificación de progreso determinado de otra app, Isla publica una copia propia con `Notification.ProgressStyle` que el sistema puede promocionar.
- No objetivos: ocultar o cancelar la original (conviven); filtro por app (queda para después); progreso indeterminado; versiones < Android 16 (siguen solo con la isla).
- Antipatrón: sondeos, wakelocks o servicios nuevos; todo cuelga del listener existente.

## Decisión del usuario
La copia convive con la original (opción 1). Ocultar la original queda como posible opción futura por app.

## Enfoques considerados
1. Copia propia con `ProgressStyle`, conviviendo con la original (elegido): único camino posible, porque solo la app dueña puede promocionar su notificación.
2. Copia + cancelar la original: descartado por ahora; rompe las acciones de la app de origen.
3. Solo la isla: ya existe; no da chip ni pantalla de bloqueo.

## Diseño
- Nueva clase `LiveUpdatePublisher` (Kotlin), llamada desde `IslandNotificationListener.onNotificationPosted` en la rama de progreso determinado, y desde `onNotificationRemoved` para retirar la copia.
- Solo si `Build.VERSION.SDK_INT >= 36`, `NotificationManager.canPostPromotedNotifications()` es `true` y el paquete de origen no es el propio (evita bucles). Si no, no se publica nada y la isla sigue igual.
- Canal propio `live_updates` con importancia por encima de `IMPORTANCE_MIN`.
- La copia: `ongoing`, título (el mismo texto que ya usa la isla), texto del cuerpo, `ProgressStyle` con el avance, `setRequestPromotedOngoing(true)`, sin `RemoteViews`, `contentIntent` de la original para abrir su app. ID estable derivado de `sbn.key`, así las actualizaciones reemplazan la copia.
- Al llegar a 100 % o al retirarse la original, se cancela la copia.
- Manifiesto: `POST_PROMOTED_NOTIFICATIONS` y `POST_NOTIFICATIONS` (runtime en API 33+, se pide desde la pantalla de ajustes). `compileSdk` sube a 36; el código nuevo va tras la comprobación de versión.
- Ajustes: interruptor global «Live Updates» (activado por defecto) y botón que abre `Settings.ACTION_APP_NOTIFICATION_PROMOTION_SETTINGS`, con aviso si el permiso no está concedido.
- Las APIs exactas (`ProgressStyle`, segmentos, canal) se comprueban en Context7 al implementar.

## Verificación
- Pruebas unitarias del mapeo progreso → copia (ID, fracción, fin).
- Prueba real en un dispositivo o emulador con Android 16: notificación de progreso de prueba → aparece el chip y la copia se actualiza y se retira. Sin ese dispositivo, queda sin verificar y se dirá. Pruebas en Nothing/CMF/HyperOS: pendientes.

## Entrega
Rama `feat/live-updates-android`, PR con CHANGELOG y actualización del README (estado y lo sin verificar), según CLAUDE.md. Sin push ni merge sin confirmación.
