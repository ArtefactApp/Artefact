# 22 · Languages (App language page and localisation)

Path conventions: Kotlin paths are relative to
`D:\clearPDF_V2\android\app\src\main\java\com\chethan616\clearpdf\`. `res/...` is
`android/app/src/main/res/...`; `strings.xml:N` is `res/values/strings.xml` line N (English).
Row/panel/section pieces are specified in `20-settings.md` §2.

---

## 1. Purpose

Lets the user pick the language of the whole interface, or follow the phone's. It is a sub-page of
Settings (page key `"app-language"`).

- **Entry:** Settings ▸ Look & feel ▸ "App language" row (`ui/desk/SettingsScreen.kt:160`), which sets
  `page = "app-language"` (`ui/desk/SettingsScreen.kt:117`, `:124`). The row's value line is
  `AppLocale.currentDisplayName(context)`: the chosen (or, if none, the current system) language, named
  in that language, first letter title-cased (`ui/desk/SettingsScreen.kt:136`, `ui/utils/AppLocale.kt:62-70`).
- Android 13+ users can also change it in system Settings ▸ Apps ▸ Artefact ▸ Language, because the build
  generates a locale config from `res/values-*` (`android/app/build.gradle.kts:304-308`) with
  `res/resources.properties` declaring `unqualifiedResLocale=en-US`.
- **Exit:** glass Back or system Back → Settings root (`ui/desk/SettingsScreen.kt:100`, `:316`). Choosing a
  language recreates the activity (see §6), which lands back on the Settings root page or further (see §7).

---

## 2. Layout (`ui/desk/SettingsScreen.kt:303-345`)

`LazyColumn(fillMaxSize, contentPadding bottom = 32.dp)`:
1. Status-bar spacer (`:313`).
2. 14 dp + `ScreenHeader` "App language" (`settings_language`, `strings.xml:474`) with Back (`:314-316`).
3. Intro "Choose the language used throughout Artefact." (`settings_language_body`, `strings.xml:475`),
   `ClearType.Body`, `inkSoft`, padding horizontal 30 / vertical 10 dp (`:317`).
4. Section heading "APP LANGUAGE" (the same `settings_language` string, uppercased) (`:319`).
5. One Panel (`:320-342`):
   - **System row** (first, no divider): icon `Globe` on a Sky tile; label "System default (%1$s)"
     (`settings_language_system`, `strings.xml:476`) where %1 = the configuration's first locale's display
     name **in the current UI language** (`getDisplayName()` with no argument) (`:308-309`, `:322-328`).
     Value "Selected" (`read_aloud_language_selected`, `strings.xml:470`) when no app language is set.
   - **One row per supported tag** (`:329-340`), in the order of `AppLocale.supportedTags`:
     label = the language's name in itself (`locale.getDisplayName(locale)`), first letter title-cased in
     that locale. Selected row: icon `Check`, tile Sky, value "Selected". Others: icon `Globe`, tile Grape,
     no value. No chevrons.
6. Nav-bar spacer (`:343`).

Rows are `SettingRow`: min height 52 dp, 30 dp icon tile r8, label `Body` up to 2 lines, value `Caption`
(`ui/desk/SettingsScreen.kt:670-687`). There is no search field and no scroll-to-selected.

---

## 3. Supported languages

`AppLocale.supportedTags = ["en", "ar", "de", "es", "fr", "it", "pt", "pt-BR", "ru"]`
(`ui/utils/AppLocale.kt:12`).

| Tag | Row label (Java `getDisplayName(self)`, title-cased; exact text comes from the device's ICU data) | Resource folder | RTL |
|---|---|---|---|
| en | English | `res/values` (default, `unqualifiedResLocale=en-US`) | no |
| ar | العربية | `res/values-ar` | yes |
| de | Deutsch | `res/values-de` | no |
| es | Español | `res/values-es` | no |
| fr | Français | `res/values-fr` | no |
| it | Italiano | `res/values-it` | no |
| pt | Português | `res/values-pt` | no |
| pt-BR | Português (Brasil) | `res/values-pt-rBR` | no |
| ru | Русский | `res/values-ru` | no |

The labels above are what Java's locale data normally returns; they are not strings in the app (unclear
beyond that; the code is `ui/desk/SettingsScreen.kt:330-331`). RTL is supported app-wide
(`android:supportsRtl="true"`, `AndroidManifest.xml:39`).

### Translation coverage (counted from the resource files)
- `res/values/strings.xml`: 1131 `<string>` entries, 4 of them `translatable="false"` (`app_name`,
  `font_outfit`, `font_jakarta`, `font_sample`: `strings.xml:13`, `:1688-1690`); 19 `<plurals>`, 2 `<string-array>`.
- Every translation (`ar`, `de`, `es`, `fr`, `it`, `pt`, `pt-rBR`, `ru`) has 1094 strings, 19 plurals,
  2 arrays. Each lacks the **same 33** English strings, which then fall back to English:
  `info_attachments, info_author, info_creator, info_fields, info_keywords, info_kind, info_no,
  info_page_size, info_pages, info_producer, info_protected, info_signed, info_size, info_slides,
  info_subject, info_tagged, info_title, info_where, info_yes, office_slide_n, office_slide_notes,
  office_slide_notes_none, photo_draw, photo_pen, widget_note_description, widget_note_name,
  widget_pick_latest, widget_pick_list, widget_pick_note, widget_recent_description, widget_recent_name,
  widget_todo_description, widget_todo_name`.
- All Settings, Liquid glass & motion and language strings are translated in all eight.
- `res/values-night` holds only `themes.xml` (not a language).
- The Arabic file notes its plurals use zero/one/two/few/many/other (`res/values-ar/strings.xml:2-6`).

---

## 4. Components and interactions

- Tap the System row → `AppLocale.select(context, "")` (`ui/desk/SettingsScreen.kt:325`).
- Tap a language row → `AppLocale.select(context, tag)` (`:337`). Tapping the already selected row still
  calls `select` (on <13 this recreates the activity again; on 13+ setting the same locales is a no-op —
  the latter is Android behaviour, not in this code).
- Press feel: `pressable` sink, haptic `Feel.Tap` (`ui/glass/Surfaces.kt:176-200`).
- No confirmation dialog, no loading state.

---

## 5. State and storage — `AppLocale` (`ui/utils/AppLocale.kt`)

| Item | Value | Cite |
|---|---|---|
| App prefs file / key | `app` / `appLanguage` (String tag; "" = system) | `:14-15` |
| Legacy (old ClearPDF) prefs file / key | `clearpdf_onboarding` / `selected_locale` | `:16-17` |
| Android 13+ store | `LocaleManager.applicationLocales` (system-owned per-app language) | `:30-33`, `:43-45` |

`selectedTag(context)` (`:29-39`), in order:
1. Android 13+: the system per-app locales; if not blank, the first tag (before ",") normalised.
2. Else the `app/appLanguage` pref if present, normalised.
3. Else the legacy `clearpdf_onboarding/selected_locale` if present, normalised.
4. Else "" (follow the system).

`normalize(tag)` (`:72-81`): `_` → `-`; "pt" → "pt"; anything starting "pt-BR" (any case) → "pt-BR"; a
case-insensitive match of a supported tag → that tag; blank → ""; **anything else → "en"**. So a system
per-app locale or legacy value that is not supported (e.g. "ja") is reported as "en" and the English row
shows Selected. "pt-PT" normalises to "en" (it is neither "pt" exactly nor "pt-BR") — follows from the code.

`currentDisplayName` (`:62-70`): selected tag, or the configuration's first locale tag when blank; name in
itself, first letter title-cased.

---

## 6. How switching works

`AppLocale.select(context, tag)` (`ui/utils/AppLocale.kt:41-50`):

**Android 13+ (API 33+):**
- `LocaleManager.applicationLocales = LocaleList.forLanguageTags(normalized)`; "" clears it (system default).
- The `app/appLanguage` pref is **not** written.
- Android applies it and recreates the activity itself: MainActivity's `configChanges` does not list
  `locale` or `layoutDirection` (`AndroidManifest.xml:99`), so the configuration change restarts it.
- `AppLocale.wrap` does nothing on 33+ (`:20`).

**Android 12 and older:**
- Writes `app/appLanguage = normalized` (`:47`) and calls `(context as? Activity)?.recreate()` (`:48`).
  `context` is Compose's `LocalContext` (`ui/desk/SettingsScreen.kt:306`); if it were not the Activity
  the recreate would silently not happen (unclear in practice; MainActivity's `setContent` normally
  provides the Activity, `MainActivity.kt:92`).
- On the new Activity, `attachBaseContext` wraps the base context (`MainActivity.kt:39-41`) with
  `AppLocale.wrap` (`ui/utils/AppLocale.kt:19-27`): reads `selectedTag`, and if not blank sets
  `Locale.setDefault(locale)` and returns `createConfigurationContext` with that locale.
- `DocumentWindowActivity` extends `MainActivity`, so it is wrapped too (`DocumentWindowActivity.kt:9`).
  `QuickPreviewActivity` and `WidgetPickActivity` extend `ComponentActivity` and do **not** call
  `AppLocale.wrap` (`preview/QuickPreviewActivity.kt:50`, `widget/WidgetPickActivity.kt:85`), so on
  Android ≤ 12 they show the system language. On 13+ the system per-app locale covers them.

**Migration from the old app (13+ only):** `AppLocale.migrateLegacyLocale` runs in `MainActivity.onCreate`
after `super.onCreate` (`MainActivity.kt:88`, `ui/utils/AppLocale.kt:52-60`): if the system per-app
locales are empty and the legacy key exists, it sets the per-app locales from the legacy value (normalised).

### Effect on other settings
- The Read aloud language is separate (`readAloud/lang`) and its "System default" follows
  `Locale.getDefault()`, which `wrap` sets on ≤ 12 (`ui/desk/SettingsScreen.kt:384-388`, `ui/utils/AppLocale.kt:24`).
- Numbers in the glass/motion page are formatted with `Locale.ROOT`, so they never change with language
  (`ui/desk/GlassMotionSettings.kt:204`, `:369`).

---

## 7. Edge cases
- After recreate, Settings' page state is plain `remember` (`ui/desk/SettingsScreen.kt:98`) and
  `settingsOpen` is a ViewModel field (`ui/AppViewModel.kt:3199`). The ViewModel survives an Activity
  recreate, so Settings stays open, but the sub-page resets to "root" (follows from the code; not tested here).
- Unsupported system language with "System default": Android picks the best resource match; strings fall
  back to `res/values` (English).
- Arabic: layout mirrors (Rows, toggles, sliders handle RTL; canvas graphs do not mirror — see doc 21 §7).
- Long native names wrap to two lines (SettingRow label maxLines 2).
- Desk titles shrink one shared size if a translation is too wide (`ui/theme/ClearTheme.kt:334-335` comment;
  implementation is outside this area).

---

## 8. Screenshots
To be filled on the second pass.

---

## 9. Rust port notes
- Page: `scroll` + `list` rows + `press`; selected state by icon swap (Check) and "Selected" caption.
- MISSING from rust-glass: localisation (string catalogue with plurals, fallback to English), RTL layout
  mirroring, locale display names in their own language (needs ICU/CLDR data, e.g. `icu_displaynames`),
  and the Android per-app locale bridge (`LocaleManager`) / activity recreate. Keep the tag list, the
  `normalize` rules and the three-level lookup (system per-app → `app/appLanguage` → legacy key) exactly.
- The engine (`D:\clearPDF_V2\engine`) is not involved.
