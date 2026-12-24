# UniFFI's Kotlin bindings reach the engine inside libartefact_android.so through JNA, which finds
# the bindings' functions and structures by reflection: keep both.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class com.chethan616.clearpdf.core.** { *; }
-keep class uniffi.** { *; }
-dontwarn java.awt.**

# The Rust side calls these activities and bridges by name through JNI: keep every name.
-keep class com.chethan616.artefact.rustui.** { *; }
-keep class dev.rustglass.** { *; }
-keep class com.google.androidgamesdk.** { *; }
