import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val repoRoot = rootProject.projectDir.parentFile
val generatedBindings = layout.buildDirectory.dir("generated/uniffi")

android {
    namespace = "com.islaburbuja.android"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.islaburbuja.android"
        minSdk = 29
        targetSdk = 35
        versionCode = 2
        versionName = "0.1.3"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // Solo las ABI para las que se compila isla-core.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    // Firma de release: claves en isla-android/keystore.properties (fuera de git; lo crea tools/instalar-android.ps1).
    val keystoreProps = Properties().apply {
        val f = rootProject.file("keystore.properties")
        if (f.exists()) f.inputStream().use { load(it) }
    }
    signingConfigs {
        if (keystoreProps.isNotEmpty()) create("release") {
            storeFile = rootProject.file(keystoreProps.getProperty("storeFile"))
            storePassword = keystoreProps.getProperty("storePassword")
            keyAlias = keystoreProps.getProperty("keyAlias")
            keyPassword = keystoreProps.getProperty("keyPassword")
        }
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
        }
    }

    buildFeatures {
        compose = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets["main"].java.srcDir(generatedBindings)
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

// Rust: cargo en PATH o en ~/.cargo/bin (Windows y Linux).
val cargoBin: String = run {
    val exe = if (System.getProperty("os.name").startsWith("Windows")) "cargo.exe" else "cargo"
    val home = File(System.getProperty("user.home"), ".cargo/bin/$exe")
    if (home.exists()) home.absolutePath else "cargo"
}
val jniLibsDir = file("src/main/jniLibs")

// Compila isla-core para arm64-v8a y x86_64 con cargo-ndk.
val buildIslaCoreLibs by tasks.registering(Exec::class) {
    workingDir = repoRoot
    // Android 15+ con páginas de 16 KB exige bibliotecas nativas alineadas a 16 KB.
    environment("RUSTFLAGS", "-C link-arg=-Wl,-z,max-page-size=16384")
    commandLine(cargoBin, "ndk", "-t", "arm64-v8a", "-t", "x86_64", "-o", jniLibsDir.absolutePath,
        "build", "-p", "isla-core", "--release")
    inputs.dir(File(repoRoot, "isla-core/src"))
    inputs.file(File(repoRoot, "isla-core/Cargo.toml"))
    outputs.dir(jniLibsDir)
}

// Compila isla-core para el host (debug, sin strip) para leer sus metadatos de UniFFI.
val buildIslaCoreHost by tasks.registering(Exec::class) {
    workingDir = repoRoot
    commandLine(cargoBin, "build", "-p", "isla-core")
    // Cargo ya es incremental; target/debug contiene binarios en uso que Gradle no puede hashear.
    doNotTrackState("cargo gestiona su propia compilación incremental")
}

// Genera los bindings Kotlin de UniFFI.
val buildIslaCore by tasks.registering(Exec::class) {
    dependsOn(buildIslaCoreLibs, buildIslaCoreHost)
    workingDir = repoRoot
    val os = System.getProperty("os.name")
    val hostLibName = when {
        os.startsWith("Windows") -> "isla_core.dll"
        os.startsWith("Mac") -> "libisla_core.dylib"
        else -> "libisla_core.so"
    }
    val lib = File(repoRoot, "target/debug/$hostLibName")
    commandLine(cargoBin, "run", "-q", "-p", "uniffi-bindgen", "--", "generate", "--library", lib.absolutePath,
        "--language", "kotlin", "--out-dir", generatedBindings.get().asFile.absolutePath)
    // Regenerar los bindings cuando cambie la API de isla-core.
    inputs.dir(File(repoRoot, "isla-core/src"))
    inputs.file(File(repoRoot, "isla-core/Cargo.toml"))
    outputs.dir(generatedBindings)
}

tasks.named("preBuild") {
    dependsOn(buildIslaCore)
}

dependencies {
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.savedstate:savedstate-ktx:1.2.1")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation(platform("androidx.compose:compose-bom:2024.10.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")

    testImplementation("junit:junit:4.13.2")

    androidTestImplementation(platform("androidx.compose:compose-bom:2024.10.01"))
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
}
