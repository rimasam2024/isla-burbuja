# Isla Android

Puente Android inicial de `isla-core` mediante UniFFI. Gradle genera las
bibliotecas nativas para `arm64-v8a` y `x86_64` y los bindings Kotlin antes de
`preBuild`.

## Requisitos

- Rust con los targets `aarch64-linux-android` y `x86_64-linux-android`.
- `cargo-ndk` y Android NDK instalados.
- JDK compatible con Gradle 8.9.

## Prueba instrumentada

Con un dispositivo o emulador Android conectado, desde esta carpeta ejecuta:

```powershell
.\gradlew.bat :app:connectedDebugAndroidTest
```

El test instrumentado llama a `core_hello("Isla")` y comprueba que la
respuesta contiene `Isla`. No es un test JVM porque la biblioteca nativa se
compila para Android.
