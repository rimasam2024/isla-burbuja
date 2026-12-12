# Notificaciones de Windows

Windows solo permite a Isla Burbuja leer las notificaciones de otras aplicaciones cuando se ejecuta con identidad de paquete y el usuario concede el acceso. La integración usa `UserNotificationListener`: se carga la lista inicial y después atiende `NotificationChanged`, sin sondeo periódico. Si falta la identidad o se deniega el permiso, el listener queda inactivo.

## Registro del paquete sparse

1. Instala las herramientas de Windows SDK que proporcionan `makeappx.exe` y `signtool.exe` y prepara los logotipos PNG requeridos en `isla-desktop/packaging/windows/Assets/`.
2. Desde PowerShell, ejecuta `register-sparse.ps1` indicando el ejecutable de Isla Burbuja, por ejemplo `./register-sparse.ps1 -Executable ../../src-tauri/target/release/isla-desktop.exe` (ajusta la ruta a tu build).
3. El script crea un certificado autofirmado, construye y firma el MSIX sparse y registra la identidad con `Add-AppxPackage -ExternalLocation`. Confía el certificado en el equipo según la política de Windows y acepta el acceso a notificaciones cuando el sistema lo solicite.

El registro debe ejecutarse en el mismo usuario de Windows que inicia la aplicación. La identidad declara la capacidad `userNotificationListener`; el manifiesto deja los archivos de la aplicación en su ubicación externa.
