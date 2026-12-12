# Módulo Comidas

Muestra en la isla lo que dice tu cuenta de la PWA de Comidas (Supabase). Es opcional: desactivado o sin sesión, no hace ninguna llamada de red.

## Conectar (escritorio, 2 pasos)
1. Abre Ajustes → **Comidas…**, escribe la **dirección de tu PWA de Comidas** (la que usas en el navegador) y pulsa **Conectar**. La isla lee de ahí la URL de Supabase y la clave publicable (son públicas por diseño); no tienes que copiarlas. En «Avanzado» puedes introducirlas a mano si usas otra instancia.
2. Inicia sesión con tu correo:
   - **Contraseña**: la misma de la PWA.
   - **Código por correo**: «Enviar código» y pega el de 6 dígitos. Requiere que la plantilla *Magic Link* de Supabase incluya `{{ .Token }}`.

La sesión se guarda en el almacén seguro del sistema (Credential Manager / Llavero); la contraseña no se guarda. **Cerrar sesión** la borra y **Desconectar** olvida también la PWA.

Los datos de otras casas los protege la RLS de Supabase: la isla solo lee lo que tu cuenta puede ver.

## Conectar (Android)
Abre la app → **Conectar con Comidas** y sigue los mismos dos pasos. La sesión se guarda cifrada con el Keystore del sistema.

## Tarjetas
| Tarjeta | Cuándo aparece |
|---|---|
| Hoy comes… | El plan cubre hoy; botones «Comida hecha» / «Cena hecha» |
| Saca del congelador | Mañana hay platos con congelados |
| Hoy toca compra | Es el día de compra de la casa y quedan productos |
| Sobras por consumir | Sobras que caducan hoy, mañana o ya caducadas |

Los cambios hechos en la PWA llegan por Realtime; a medianoche se recalcula el día.
