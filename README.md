<div align="center">

<img src="docs/media/artefact-icon.png" alt="Artefact app icon" width="112">

# Artefact

### PDF editor, Word, Excel and PowerPoint, notes and scanner in one free, offline app for Android and desktop

Think Apple Preview, Keynote and Microsoft Word put through a blender: one liquid-glass app that reads, marks up, signs and edits your documents, presents your slides and keeps your notes. No ads, no account, no internet.

<p>
  <a href="https://trendshift.io/repositories/107392?utm_source=repository-badge&utm_medium=badge&utm_campaign=badge-repository-107392" target="_blank" rel="noopener noreferrer"><img src="https://trendshift.io/api/badge/repositories/107392" alt="Chethan616%2FClearPDF | Trendshift" width="250" height="55"/></a>
</p>

<p>
  <a href="https://github.com/ArtefactApp/Artefact/releases/latest"><img src="https://img.shields.io/badge/Download-Android%20APK-0A84FF?style=for-the-badge&logo=android&logoColor=white" alt="Download the Artefact APK for Android"></a>
  <a href="#build-from-source"><img src="https://img.shields.io/badge/Desktop-build%20from%20source-1D1D1F?style=for-the-badge&logo=rust&logoColor=white" alt="Build Artefact for desktop from source"></a>
  <a href="https://github.com/ArtefactApp/Artefact/issues/new/choose"><img src="https://img.shields.io/badge/Report-an%20issue-FF375F?style=for-the-badge&logo=github&logoColor=white" alt="Report a problem or request a feature"></a>
</p>

<p>
  <a href="https://github.com/ArtefactApp/Artefact/stargazers"><img src="https://img.shields.io/github/stars/ArtefactApp/Artefact?style=flat-square&color=FF9F0A" alt="GitHub stars"></a>
  <a href="https://github.com/ArtefactApp/Artefact/releases/latest"><img src="https://img.shields.io/github/v/release/ArtefactApp/Artefact?style=flat-square&color=0A84FF&label=latest%20release" alt="Latest release"></a>
  <a href="https://github.com/ArtefactApp/Artefact/releases"><img src="https://img.shields.io/github/downloads/ArtefactApp/Artefact/total?style=flat-square&color=BF5AF2&label=installs" alt="Total installs from GitHub releases"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-30D158?style=flat-square" alt="MIT or Apache-2.0 license"></a>
  <img src="https://img.shields.io/badge/Android-10%2B-3DDC84?style=flat-square&logo=android&logoColor=white" alt="Android 10 or newer">
  <img src="https://img.shields.io/badge/built%20with-Rust-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust">
</p>

<h3>Watch the trailer</h3>

<p>
  <a href="docs/media/artefact-trailer-16x9.mp4"><img src="docs/media/artefact-trailer-preview.gif" alt="Artefact trailer preview: tap to watch the full trailer with sound" width="100%"></a>
  <br>
  <sub><a href="docs/media/artefact-trailer-16x9.mp4">Trailer, 16:9 (4K 60 fps)</a> · <a href="docs/media/artefact-trailer-9x16.mp4">Vertical cut, 9:16</a></sub>
</p>

</div>

## Screenshots & Demo

<p align="center">
  <a href="docs/media/artefact-demo.mp4">
    <img src="docs/media/artefact-demo.gif" width="70%" alt="Artefact walkthrough demo">
  </a>
  <br>
  <sub>No need to open the app — tap a PDF, Word doc or spreadsheet in WhatsApp, Gmail or any app and it surfaces as a floating glass card, right over your chat. Like Apple's Quick Look on Android. Swipe up to open it fully in Artefact.</sub>
</p>

<table align="center">
  <tr>
    <td align="center"><img src="docs/media/01-home.png" width="200" alt="Artefact home desk"></td>
    <td align="center"><img src="docs/media/02-shopping-list.png" width="200" alt="Shopping list on the desk"></td>
    <td align="center"><img src="docs/media/03-files-menu.png" width="200" alt="Files and menu"></td>
  </tr>
  <tr>
    <td align="center"><img src="docs/media/04-pdf-viewer.png" width="200" alt="PDF viewer"></td>
    <td align="center"><img src="docs/media/05-thought-note.png" width="200" alt="Thought of the day note"></td>
    <td align="center"><img src="docs/media/05-tools.png" width="200" alt="PDF tools"></td>
  </tr>
</table>

## One app instead of five

| You would open | In Artefact |
|---|---|
| A PDF editor (Acrobat, Preview) | Read, search, highlight, draw, edit text and pictures, fill forms, sign, organise, merge, split, compress, protect |
| Microsoft Word | Open and edit .docx, .doc, .odt, .rtf, Markdown and text; export to PDF |
| Excel | Edit cells and formulas in .xlsx, .xls, .ods and .csv, with sheet tabs |
| Keynote or PowerPoint | View .pptx slides, present them full screen, export to PDF |
| A scanner app | Scan paper to PDF, recognise its text on the device, read and make QR codes |
| A notes app | Notes, to-do and shopping lists, voice memos, mind maps, photo editing |

### PDF editor and reader
- Continuous or single page, thumbnails, bookmarks, reading mode, search and read aloud.
- Markup with pens, highlighter, shapes, text and a ruler.
- Fill and sign, including certificate (digital ID) signatures.
- Organise, crop, extract, combine, split, compress and password-protect.

### Notes, photos and voice
- A home desk of cards: tick a list, play a voice note or pin what matters without opening it.
- A photo editor with crop, straighten, light and colour controls, and markup.
- Mind maps, a quick to-do tile, and home-screen widgets.

### Made to feel good
- Liquid-glass surfaces and fluid motion, light and dark, with a plain "Clean" look if you prefer it.
- Safari-style tabs for open documents, and Quick Preview: open a file from a chat and it floats over that app.
- Twelve languages: English, Arabic, German, Spanish, French, Italian, Portuguese (Brazil and Portugal), Russian, Simplified Chinese, Turkish and Vietnamese.

## Private by design

The Android app does not ask for the `INTERNET` permission. There are no analytics, ads or accounts, and your documents, notes and recordings stay on your device. See [PRIVACY.md](PRIVACY.md).

## Download

Get the APK from the [latest release](https://github.com/ArtefactApp/Artefact/releases/latest). Most phones need `-arm64-v8a.apk`. Artefact needs Android 10 or newer and installs over ClearPDF as an update.

> The published releases are still the Kotlin app. The Rust version described here is on `main` and is coming as the next beta, for 64-bit devices.

### Install via Obtainium

[Obtainium](https://github.com/ImranR98/Obtainium) tracks this repository's releases and installs updates automatically.

<p>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/ArtefactApp/Artefact"><img src="https://img.shields.io/badge/Add%20to-Obtainium-1B5E20?style=for-the-badge&logo=f-droid&logoColor=white" alt="Add to Obtainium"></a>
</p>

Tap the badge on your phone with Obtainium installed — it opens the add-app screen pre-filled. GitHub strips raw `obtainium://` links from README buttons, so the badge goes through Obtainium's redirect page instead of linking directly.

If the badge doesn't open the app, add it manually:

1. Open Obtainium → **Add App**.
2. Paste `https://github.com/ArtefactApp/Artefact`.
3. Pick the APK suffix for your device from the table above when prompted.

### Install the latest APK via ADB

Useful for quick sideloading from a PC or emulator testing:

```bash
# 1 — download the arm64 APK from the latest release
curl -L -o artefact.apk \
  "$(curl -s https://api.github.com/repos/ArtefactApp/Artefact/releases/latest \
     | grep browser_download_url | grep arm64-v8a | cut -d '"' -f 4)"

# 2 — install over USB (or use -s <device-serial> to target a specific device)
adb install -r artefact.apk
```

On Windows (PowerShell):

```powershell
# 1 — download
$url = (Invoke-RestMethod "https://api.github.com/repos/ArtefactApp/Artefact/releases/latest").assets |
       Where-Object { $_.name -like "*arm64*" } |
       Select-Object -ExpandProperty browser_download_url
Invoke-WebRequest $url -OutFile artefact.apk

# 2 — install
adb install -r artefact.apk
```

> **Tip:** Use `adb install -r -d artefact.apk` if you are downgrading from a newer build. For emulators grab the `-x86_64.apk` instead.

## Build from source

The app is written in Rust: the interface on [rust-glass](https://github.com/ArtefactApp/rust-glass), the documents on Artefact's own engine. You need [Rust](https://rustup.rs).

```bash
git clone https://github.com/ArtefactApp/Artefact.git
cd Artefact/rust-app

cargo run --release -p artefact-app      # desktop
bash android/build.sh install            # Android: also needs the SDK, NDK, JDK 17+ and cargo-ndk
```

| Path | What it is |
|---|---|
| `rust-app/` | The app in Rust, for Android and desktop |
| `engine/` | The Rust document engine: PDF, Word, Excel, PowerPoint and images |
| `android/` | The Kotlin app the current releases are built from |
| `docs/` | Design notes and media |

## Featured by HowToMen

ClearPDF, now Artefact, was featured by HowToMen: [watch from 9:08](https://www.youtube.com/watch?v=TYNzg59ke30&t=548s).

## Contributing and support

[Report a bug](https://github.com/ArtefactApp/Artefact/issues/new?template=bug_report.yml), [request a feature](https://github.com/ArtefactApp/Artefact/issues/new?template=feature_request.yml) or join the [discussions](https://github.com/ArtefactApp/Artefact/discussions). See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). You can [sponsor the project](https://github.com/sponsors/Chethan616), and a star helps others find it.

<h3>Star history</h3>

<a href="https://star-history.com/#ArtefactApp/Artefact&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=ArtefactApp/Artefact&type=Date&theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=ArtefactApp/Artefact&type=Date">
    <img alt="Star history of Artefact" src="https://api.star-history.com/svg?repos=ArtefactApp/Artefact&type=Date" width="480">
  </picture>
</a>


## FAQ

<details>
<summary><strong>Is Artefact a free, open-source PDF editor for Android?</strong></summary>

Yes. It is free under MIT or Apache-2.0, with no ads, no in-app purchases and no account.
</details>

<details>
<summary><strong>Does it work offline?</strong></summary>

Yes. The Android app has no internet permission, so nothing is uploaded.
</details>

<details>
<summary><strong>Can it edit Word and Excel files?</strong></summary>

Yes. Word documents and spreadsheets can be edited and saved. PowerPoint files can be viewed, presented and exported to PDF.
</details>

<details>
<summary><strong>Is there a Windows, macOS or Linux version?</strong></summary>

The desktop app builds from source. There are no packaged desktop downloads yet.
</details>

<details>
<summary><strong>Is this the same app as ClearPDF?</strong></summary>

Yes, its next version. The old code is on the [`clearPDF`](https://github.com/ArtefactApp/Artefact/tree/clearPDF) branch.
</details>

## Credits

Artefact is built on [PdfCraft for Android](https://github.com/artcraft-android/pdfcraft-android) by the ArtCraft Team and storytold's PdfCraft, WordCraft, DeckCraft, GridCraft and LightCraft engines.

- [rust-glass](https://github.com/MasterKPG/rust-glass) by Mohammad Amara (MIT), the library the Rust interface is built on. Artefact uses [its own fork](https://github.com/ArtefactApp/rust-glass).
- [AndroidLiquidGlass](https://github.com/Kyant0/AndroidLiquidGlass) by Kyant0 for liquid-glass backdrop effects (Apache-2.0).
- [AndroidLiquidGlassView](https://github.com/QmDeve/AndroidLiquidGlassView) by QmDeve for motion techniques (MIT).
- [UniFFI](https://github.com/mozilla/uniffi-rs) by Mozilla for Rust–Kotlin bindings (MPL-2.0).

Every work Artefact uses, with its licence, is listed in [ATTRIBUTION.md](ATTRIBUTION.md), [NOTICE](NOTICE) and the app's **Settings ▸ Built with open source**. You can also [sponsor the project on GitHub](https://github.com/sponsors/Chethan616).

## License

Artefact is licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option. Third-party works keep their own licences, listed in [ATTRIBUTION.md](ATTRIBUTION.md) and [NOTICE](NOTICE).

Apple, Preview and Keynote are trademarks of Apple Inc.; Microsoft, Word, Excel and PowerPoint of Microsoft; Acrobat of Adobe. Artefact is not affiliated with or endorsed by any of them.
