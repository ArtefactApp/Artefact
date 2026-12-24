// Artefact on rust-glass as an Android app. The native library comes from
// ../build.sh, which puts it in src/main/jniLibs before calling Gradle.
//
// Quick Preview is the Kotlin app's (Jetpack Compose, the :backdrop glass), ported as it is under
// src/main/java/com/chethan616/clearpdf; it reaches the engine inside libartefact_android.so
// through the UniFFI Kotlin bindings (core/artefact.kt, made by ../gen-bindings.sh) over JNA.
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.chethan616.artefact.rustui"
    compileSdk = 37
    // Gradle strips the native libraries' symbols in release builds with this NDK's llvm-strip.
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "com.chethan616.artefact.rustui"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        // Phones, and the x86_64 emulator when build.sh made a library for it.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    buildTypes {
        release {
            // R8 shrinks the Kotlin/Compose code of Quick Preview (keep rules in proguard-rules.pro).
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // A test app: signed with the debug key so it installs directly.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    // GlassActivity ships with the library.
    // build.sh passes the library's Java folder (wherever cargo checked it out).
    val rustGlassJava = (findProperty("rustGlassJava") as String?)
        ?: error("Build with rust-app/android/build.sh, which sets -PrustGlassJava")
    sourceSets["main"].java.directories.add(rustGlassJava)

    buildFeatures { compose = true }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The native library stays uncompressed in the APK and is used in place: no second,
    // unpacked copy on the phone (installed size = APK size), and a faster start.
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    // The version android-activity 0.6 is written for.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core:1.16.0")
    // The system splash held until the first frame, and its exit animation
    implementation("androidx.core:core-splashscreen:1.0.1")

    // Quick Preview (Kotlin, Compose)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.material.icons.extended)
    implementation(libs.androidx.compose.foundation)
    implementation(project(":backdrop"))
    implementation(libs.kyant.shapes)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.androidx.exifinterface)
    // UniFFI's Kotlin bindings call the engine through JNA
    implementation(libs.jna) { artifact { type = "aar" } }
}
