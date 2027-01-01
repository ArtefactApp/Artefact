package com.chethan616.artefact.rustui;

/**
 * Open in new window (the Kotlin app's WindowActivity, #152): one document in an Android task of
 * its own, beside the main window in split screen or as its own card in Recents. The whole app
 * runs again in a process of its own (the native library holds one window per process) and opens
 * the file it is started with ({@code RUST_GLASS_ARTEFACT_OPEN}, read by the library at the start).
 * Its task leaves Recents once it is closed.
 */
public class WindowActivity extends ArtefactActivity {
}
