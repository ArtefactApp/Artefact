package com.chethan616.clearpdf.ui

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal

/**
 * App lock and locked notes (the Kotlin app's #187): Android's own prompt, a fingerprint or face, or
 * the phone's PIN, pattern or password. Nothing is stored by Artefact: the phone checks who it is.
 * In the Rust app the switch is kept by the activity's SettingsBridge (`host` preferences).
 */
object AppLock {
    /** Whether the phone has a screen lock to check against (without one there's nothing to ask). */
    fun canLock(context: Context): Boolean =
        context.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true

    /** Settings ▸ App lock is on (and the phone has a screen lock to ask for). */
    fun isOn(context: Context): Boolean =
        context.getSharedPreferences("host", Context.MODE_PRIVATE).getBoolean("app_lock", false) && canLock(context)

    /**
     * Asks [activity]'s user to prove it's them; [then] runs only when they do, [cancelled] when they
     * back out of the prompt, or when it can't be shown (it fails closed: nothing opens).
     */
    fun ask(activity: Activity, title: String, cancelled: () -> Unit = {}, then: () -> Unit) {
        if (!canLock(activity)) return then()
        runCatching {
            val prompt = BiometricPrompt.Builder(activity).setTitle(title).apply {
                if (Build.VERSION.SDK_INT >= 30) setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL)
                else @Suppress("DEPRECATION") setDeviceCredentialAllowed(true)
            }.build()
            prompt.authenticate(CancellationSignal(), activity.mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) = then()

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) = cancelled()
            })
        }.onFailure { cancelled() }
    }
}
