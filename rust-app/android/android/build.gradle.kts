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

// The release key, in the variables the Kotlin app's release workflow sets. With it the APK is the
// app people have (same id, same key: an update). Without it, a test app that installs beside it.
val releaseStore = System.getenv("CLEARPDF_UPLOAD_STORE_FILE")?.takeIf { it.isNotBlank() }?.let(::file)
// The Kotlin app's version code: above 3.0.0-beta.13's, whichever ABI was installed.
val appVersion = providers.gradleProperty("artefact.version").get()
val appVersionCode = run {
    val m = requireNotNull(Regex("""(\d+)\.(\d+)\.(\d+)(?:-[a-z]+(?:\.(\d+))?)?""").matchEntire(appVersion)) { appVersion }
    val (major, minor, patch) = (1..3).map { m.groupValues[it].toInt() }
    val pre = if ('-' in appVersion) m.groupValues[4].toIntOrNull() ?: 1 else 99
    // As the Kotlin app: the last digit names the ABI of a one-ABI APK, 0 the universal one.
    val abi = mapOf("armeabi-v7a" to 1, "arm64-v8a" to 2, "x86_64" to 3)[System.getenv("ABIS")?.trim()] ?: 0
    (((major * 100 + minor) * 100 + patch) * 100 + pre) * 10 + abi
}
// F-Droid's build: the released app's id, left unsigned (it copies the signature from GitHub's APK).
val unsigned = providers.gradleProperty("artefact.unsigned").orNull == "true"
val released = releaseStore != null || unsigned

android {
    namespace = "com.chethan616.artefact.rustui"
    compileSdk = 37
    // Gradle strips the native libraries' symbols in release builds with this NDK's llvm-strip.
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = if (released) "com.chethan616.clearpdf" else "com.chethan616.artefact.rustui"
        minSdk = 29
        targetSdk = 36
        versionCode = appVersionCode
        versionName = appVersion
        // Phones, and the x86_64 emulator when build.sh made a library for it.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    signingConfigs {
        if (releaseStore != null) {
            create("release") {
                storeFile = releaseStore
                storePassword = System.getenv("CLEARPDF_UPLOAD_STORE_PASSWORD")
                keyAlias = System.getenv("CLEARPDF_UPLOAD_KEY_ALIAS")
                keyPassword = System.getenv("CLEARPDF_UPLOAD_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            // R8 shrinks the Kotlin/Compose code of Quick Preview (keep rules in proguard-rules.pro).
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (unsigned) null else signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
            // reproducible builds: no record of the checkout in the APK
            vcsInfo { include = false }
        }
    }

    // The launcher shortcuts name the package, so the released app has its own copy of them.
    if (released) sourceSets["release"].res.directories.add("src/store/res")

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
