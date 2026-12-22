# artefact-mac

Artefact for the Mac: a pure-Rust window ([iced](https://iced.rs), wgpu) on the same engine the Android app uses
(`artefact-mobile`, called directly: no UniFFI). The screens follow the Android app (desk, Files, Tools,
viewer, notes, settings) laid out for a desktop window: sidebar, menu bar, docked tool panel.

```sh
cd engine
cargo run -p artefact-mac -- path/to/file.pdf        # dev build
cargo run -p artefact-mac --example selftest <dir>   # runs every tool with the arguments the UI sends (needs <dir>/sample.pdf)
../packaging/package-mac.sh                          # dist/Artefact.app and a DMG
```

Files are found through Spotlight (`mdfind`) in the home folder; nothing touches the network.

## Third-party

| What | Licence |
|---|---|
| iced, muda, cpal, rfd, png | MIT / Apache-2.0 |
| Lucide icons (`assets/icons`) | ISC |
| Plus Jakarta Sans, Doto, DM Serif Display, Fraunces (`assets/fonts`, the Android app's own files) | OFL |
