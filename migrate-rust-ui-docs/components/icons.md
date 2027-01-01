# Icons

Paths are relative to `android/app/src/main/java/com/chethan616/clearpdf/`.

## Sources

| Source | What | Source line |
|---|---|---|
| `LucideIcons` object | The app's icon names, each mapped to a **Material Symbols Rounded** vector (`androidx.compose.material.icons`), "the old ClearPDF's set, under the names the code has always used" | `ui/AppIcons.kt:10-169` |
| `HighlighterGlyph` | A custom filled marker glyph (24×24) used for `LucideIcons.Highlighter` | `ui/AppIcons.kt:171-188` |
| `BackArrow` | Material rounded `arrow_back_ios_new` path, filled, used by `GlassBackButton` at 16 dp | `ui/glass/Buttons.kt:313-321` |
| `LucideSet` (generated) | Lucide SVGs from `engine/assets/icons` (225 files) turned into stroke vectors at build time by `LucideIconsTask` | `android/app/build.gradle.kts:152-218` |
| `lucide(name, paths)` | Builder for `LucideSet`: 24×24 viewport, no fill, black stroke 2.0 (`ICON_STROKE`), round caps and joins; auto-mirrored in RTL only for `arrow-left`, `arrow-right`, `chevron-left`, `chevron-right` | `ui/Icons.kt:11-33` |
| Direct Material icons | Photo editor only: `Icons.Rounded.WbSunny`, `Details`, `Vignette`, `BlurOn` (×2), `Flip`, `GridOn` | `ui/notes/PhotoEditor.kt:173`, `178`, `179`, `188`, `897`, `926`, `927` |

Notes:
- `LucideSet` is generated but **no code references `LucideSet.`** (grep of `android/app/src/main/java` finds no
  use). The comment in `ui/AppIcons.kt:11-12` says unmatched icons "stay the Lucide drawing in LucideSet", but
  today every `LucideIcons` entry is a Material icon or the Highlighter glyph.
- Material icons are filled glyphs; tint them with the ink of the surface (`GlassIcon`, `surfaces.md`).
- Auto-mirroring: Material `AutoMirrored.Rounded.*` icons flip in RTL (listed as `AutoMirrored.…` below);
  the others do not.
- Sizes in use: 24 dp default (`BarIcon` `ui/Components.kt:133`), 22/24 dp tab icons (`ui/glass/Tabs.kt:165`),
  19 dp menu row icons (`ui/glass/Overlays.kt:379`, `ui/glass/MorphButton.kt:414`), 17 dp in sheet row squares
  (`ui/Components.kt:377`), 16 dp Back arrow (`ui/glass/Buttons.kt:333`), 14 dp tick check (`ui/glass/Pages.kt:82`).

## `iconAccent(icon)` — the candy an icon wears in rows and menus

`ui/Components.kt:113-120`: palette `[Tomato, Tangerine, Mint, Sky, Grape, Bubblegum]` (lemon and lime left
out, too pale); index = `(icon.name.hashCode() and 0x7fffffff) % 6`. `icon.name` is the Material vector's name
(e.g. `"Rounded.Search"`), so one action keeps one colour everywhere. The port must use the same string and
Java `String.hashCode` to get identical colours. Used by `SheetRow` and `ui/viewer/ViewerBars.kt`.

## Every icon

Columns: code name, Material icon (`Rounded.X` = `Icons.Rounded.X`, `AutoMirrored.Rounded.X` =
`Icons.AutoMirrored.Rounded.X`, `Outlined.X`), definition line, files that use it (grep of
`LucideIcons.<Name>`). Two names are defined but unused: `Glasses` and `Volume2`.

| Name | Material icon | Defined | Used in |
|---|---|---|---|
| `AArrowDown` | Rounded.TextDecrease | ui/AppIcons.kt:16 | ui/viewer/FillSign.kt |
| `AArrowUp` | Rounded.TextIncrease | ui/AppIcons.kt:17 | ui/viewer/FillSign.kt |
| `ALargeSmall` | Rounded.FormatSize | ui/AppIcons.kt:18 | ui/viewer/Tools.kt |
| `AlignCenter` | Rounded.FormatAlignCenter | ui/AppIcons.kt:19 | ui/sheets/SheetViewer.kt, ui/viewer/Edit.kt, ui/viewer/WordEdit.kt |
| `AlignJustify` | Rounded.FormatAlignJustify | ui/AppIcons.kt:20 | ui/viewer/Edit.kt |
| `AlignLeft` | AutoMirrored.Rounded.FormatAlignLeft | ui/AppIcons.kt:21 | ui/sheets/SheetViewer.kt, ui/viewer/Edit.kt, ui/viewer/WordEdit.kt |
| `AlignRight` | AutoMirrored.Rounded.FormatAlignRight | ui/AppIcons.kt:22 | ui/sheets/SheetViewer.kt, ui/viewer/Edit.kt, ui/viewer/WordEdit.kt |
| `ArrowUpDown` | Rounded.SwapVert | ui/AppIcons.kt:23 | ui/desk/FilesScreen.kt |
| `AudioLines` | Rounded.GraphicEq | ui/AppIcons.kt:24 | ui/desk/SettingsScreen.kt, ui/home/HomeScreen.kt, ui/viewer/ReadAloud.kt |
| `Bold` | Rounded.FormatBold | ui/AppIcons.kt:25 | ui/notes/NoteEditor.kt, ui/sheets/SheetViewer.kt, ui/viewer/ViewerOverlays.kt, ui/viewer/WordEdit.kt |
| `SplitWindow` | Rounded.VerticalSplit | ui/AppIcons.kt:27 | ui/desk/FileMenu.kt |
| `BookOpen` | Rounded.AutoStories | ui/AppIcons.kt:29 | ui/viewer/ViewerSheets.kt |
| `BookOpenText` | AutoMirrored.Rounded.MenuBook | ui/AppIcons.kt:30 | ui/ClearApp.kt, ui/viewer/ViewerSheets.kt |
| `Bookmark` | Rounded.Bookmark | ui/AppIcons.kt:31 | ui/viewer/ViewerSheets.kt |
| `BookmarkMinus` | Rounded.BookmarkRemove | ui/AppIcons.kt:32 | ui/ClearApp.kt, ui/viewer/ViewerSheets.kt |
| `BookmarkPlus` | Rounded.BookmarkAdd | ui/AppIcons.kt:33 | ui/viewer/ViewerSheets.kt |
| `BrushCleaning` | Rounded.CleaningServices | ui/AppIcons.kt:34 | ui/desk/FilesScreen.kt, ui/desk/SettingsScreen.kt, ui/notes/NoteEditor.kt, ui/notes/PhotoEditor.kt |
| `Camera` | Rounded.PhotoCamera | ui/AppIcons.kt:35 | ui/desk/Common.kt, ui/notes/NoteEditor.kt, ui/ToolScreens.kt, ui/viewer/PagesScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerScreen.kt |
| `Check` | Rounded.Check | ui/AppIcons.kt:36 | ui/Components.kt, ui/desk/Common.kt, ui/desk/FilesScreen.kt, ui/desk/GlassMotionSettings.kt, ui/desk/SettingsScreen.kt, ui/glass/Pages.kt, ui/home/Cards.kt, ui/notes/MindMap.kt, ui/notes/NoteEditor.kt, ui/notes/PhotoEditor.kt, ui/sheets/SheetViewer.kt, ui/viewer/Edit.kt, ui/viewer/FillSign.kt, ui/viewer/PagesScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ReadAloud.kt, ui/viewer/Tools.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerSheets.kt, ui/viewer/WordEdit.kt, widget/WidgetPickActivity.kt |
| `ChevronDown` | Rounded.KeyboardArrowDown | ui/AppIcons.kt:37 | ui/desk/GlassMotionSettings.kt, ui/desk/SettingsScreen.kt, ui/sheets/SheetViewer.kt, ui/viewer/DigitalSign.kt, ui/viewer/ViewerBars.kt |
| `ChevronLeft` | AutoMirrored.Rounded.KeyboardArrowLeft | ui/AppIcons.kt:38 | ui/Components.kt, ui/sheets/SheetViewer.kt, ui/ToolScreens.kt, ui/viewer/CommentPanel.kt, ui/viewer/Forms.kt, ui/viewer/ViewerSheets.kt |
| `ChevronRight` | AutoMirrored.Rounded.KeyboardArrowRight | ui/AppIcons.kt:39 | ui/Components.kt, ui/desk/FilesScreen.kt, ui/desk/SettingsScreen.kt, ui/onboarding/Onboarding.kt, ui/ToolScreens.kt, ui/viewer/CommentPanel.kt, ui/viewer/Forms.kt, ui/viewer/ViewerSheets.kt |
| `ChevronUp` | Rounded.KeyboardArrowUp | ui/AppIcons.kt:40 | ui/desk/SettingsScreen.kt, ui/sheets/SheetViewer.kt, ui/viewer/CommentList.kt, ui/viewer/DigitalSign.kt, ui/viewer/ViewerBars.kt |
| `Circle` | Rounded.RadioButtonUnchecked | ui/AppIcons.kt:41 | ui/viewer/DigitalSign.kt |
| `CircleCheck` | Rounded.CheckCircle | ui/AppIcons.kt:42 | ui/viewer/ViewerScreen.kt |
| `CircleDashed` | Rounded.RadioButtonUnchecked | ui/AppIcons.kt:43 | ui/viewer/DigitalSign.kt |
| `CircleDot` | Rounded.RadioButtonChecked | ui/AppIcons.kt:44 | ui/viewer/DigitalSign.kt |
| `CircleMinus` | Rounded.RemoveCircle | ui/AppIcons.kt:45 | ui/desk/FileMenu.kt, ui/desk/FilesScreen.kt |
| `CircleX` | Rounded.Cancel | ui/AppIcons.kt:46 | ui/desk/FilesScreen.kt, ui/home/HomeScreen.kt, ui/viewer/DigitalSign.kt |
| `CodeXml` | Rounded.Code | ui/AppIcons.kt:47 | ui/desk/SettingsScreen.kt |
| `Combine` | AutoMirrored.Rounded.MergeType | ui/AppIcons.kt:48 | ui/desk/Common.kt, ui/desk/FilesScreen.kt, ui/home/CreateDock.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `Compass` | Rounded.Explore | ui/AppIcons.kt:49 | ui/desk/SettingsScreen.kt |
| `Copy` | Rounded.ContentCopy | ui/AppIcons.kt:50 | ui/desk/FileMenu.kt, ui/desk/SettingsScreen.kt, ui/viewer/CommentList.kt, ui/viewer/CommentPanel.kt, ui/viewer/ViewerOverlays.kt, ui/viewer/ViewerSheets.kt |
| `Crop` | Rounded.Crop | ui/AppIcons.kt:51 | ui/desk/Common.kt, ui/notes/PhotoEditor.kt, ui/ToolScreens.kt, ui/viewer/PageMenu.kt, ui/viewer/PagesScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `Ellipsis` | Rounded.MoreHoriz | ui/AppIcons.kt:52 | preview/QuickPreview.kt, ui/desk/FilesScreen.kt, ui/home/DeskPages.kt, ui/notes/MindMap.kt, ui/notes/NoteEditor.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerSheets.kt |
| `EllipsisVertical` | Rounded.MoreVert | ui/AppIcons.kt:53 | ui/desk/Common.kt, ui/viewer/CommentList.kt |
| `ExternalLink` | AutoMirrored.Rounded.OpenInNew | ui/AppIcons.kt:54 | preview/QuickPreview.kt, ui/desk/FileMenu.kt, ui/desk/SettingsScreen.kt, ui/sheets/SheetViewer.kt |
| `Eye` | Rounded.Visibility | ui/AppIcons.kt:55 | ui/Components.kt, ui/notes/MindMap.kt, ui/ToolScreens.kt |
| `EyeOff` | Rounded.VisibilityOff | ui/AppIcons.kt:56 | ui/Components.kt, ui/home/HomeScreen.kt, ui/notes/MindMap.kt, ui/ToolScreens.kt |
| `File` | AutoMirrored.Rounded.InsertDriveFile | ui/AppIcons.kt:57 | ui/viewer/PagesScreen.kt, ui/viewer/ViewerSheets.kt |
| `FileArchive` | Rounded.FolderZip | ui/AppIcons.kt:58 | ui/desk/Common.kt, ui/desk/FileMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `FileDown` | Rounded.FileDownload | ui/AppIcons.kt:59 | preview/QuickPreview.kt, ui/desk/FileMenu.kt |
| `FileLock2` | Rounded.Lock | ui/AppIcons.kt:60 | ui/desk/Common.kt, ui/desk/FileMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `FileOutput` | Rounded.FileUpload | ui/AppIcons.kt:61 | ui/desk/Common.kt, ui/desk/FileMenu.kt, ui/notes/MindMap.kt, ui/viewer/PagesScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `FilePenLine` | Rounded.EditNote | ui/AppIcons.kt:62 | engine/DocumentTypes.kt, ui/desk/Common.kt, ui/desk/FileMenu.kt, ui/home/HomeScreen.kt, ui/onboarding/Onboarding.kt, ui/viewer/PageMenu.kt, ui/viewer/PagesScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerOverlays.kt, ui/viewer/ViewerSheets.kt |
| `FilePlus` | AutoMirrored.Rounded.NoteAdd | ui/AppIcons.kt:63 | ui/viewer/PagesScreen.kt |
| `FilePlus2` | AutoMirrored.Rounded.NoteAdd | ui/AppIcons.kt:64 | ui/desk/Common.kt, ui/viewer/QuickTools.kt |
| `FileStack` | Rounded.FileCopy | ui/AppIcons.kt:65 | ui/viewer/PagesScreen.kt |
| `FileText` | Rounded.Description | ui/AppIcons.kt:66 | engine/DocumentTypes.kt, ui/desk/Common.kt, ui/home/HomeScreen.kt, ui/ToolScreens.kt, ui/viewer/ViewerSheets.kt, widget/WidgetPickActivity.kt |
| `Contrast` | Rounded.Contrast | ui/AppIcons.kt:67 | ui/notes/PhotoEditor.kt |
| `Highlights` | Rounded.Flare | ui/AppIcons.kt:68 | ui/notes/PhotoEditor.kt |
| `Shadows` | Rounded.DarkMode | ui/AppIcons.kt:69 | ui/notes/PhotoEditor.kt |
| `Droplet` | Rounded.WaterDrop | ui/AppIcons.kt:70 | ui/notes/PhotoEditor.kt |
| `MoreHorizontal` | Rounded.MoreHoriz | ui/AppIcons.kt:71 | ui/sheets/SheetViewer.kt |
| `PaintBucket` | Rounded.FormatColorFill | ui/AppIcons.kt:72 | ui/sheets/SheetViewer.kt |
| `WrapText` | AutoMirrored.Rounded.WrapText | ui/AppIcons.kt:73 | ui/sheets/SheetViewer.kt |
| `Percent` | Rounded.Percent | ui/AppIcons.kt:74 | ui/sheets/SheetViewer.kt |
| `RowsAdd` | Rounded.TableRows | ui/AppIcons.kt:75 | ui/notes/MindMap.kt, ui/sheets/SheetViewer.kt |
| `ColumnsAdd` | Rounded.ViewColumn | ui/AppIcons.kt:76 | ui/sheets/SheetViewer.kt |
| `Italic` | Rounded.FormatItalic | ui/AppIcons.kt:77 | ui/sheets/SheetViewer.kt, ui/viewer/WordEdit.kt |
| `ListOrdered` | Rounded.FormatListNumbered | ui/AppIcons.kt:78 | ui/viewer/WordEdit.kt |
| `FilePdf` | Rounded.PictureAsPdf | ui/AppIcons.kt:79 | ui/notes/MindMap.kt, ui/sheets/SheetViewer.kt, ui/viewer/PageMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `SaveAs` | Rounded.SaveAs | ui/AppIcons.kt:80 | ui/home/HomeScreen.kt, ui/sheets/SheetViewer.kt, ui/viewer/QuickTools.kt |
| `ArrowUpRight` | AutoMirrored.Rounded.OpenInNew | ui/AppIcons.kt:81 | ui/desk/SettingsScreen.kt |
| `Files` | Rounded.FileCopy | ui/AppIcons.kt:82 | engine/DocumentTypes.kt, ui/desk/SettingsScreen.kt |
| `Globe` | Rounded.Language | ui/AppIcons.kt:83 | ui/desk/SettingsScreen.kt |
| `Presentation` | Rounded.Slideshow | ui/AppIcons.kt:84 | engine/DocumentTypes.kt, ui/home/HomeScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `Sheet` | Rounded.TableChart | ui/AppIcons.kt:85 | engine/DocumentTypes.kt, ui/home/HomeScreen.kt, ui/sheets/SheetViewer.kt |
| `FolderOpen` | Rounded.FolderOpen | ui/AppIcons.kt:86 | ui/desk/FilesScreen.kt, ui/home/CreateDock.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/ToolScreens.kt, ui/viewer/DigitalSign.kt, ui/viewer/ViewerSheets.kt |
| `FolderPlus` | Rounded.CreateNewFolder | ui/AppIcons.kt:87 | ui/desk/FilesScreen.kt |
| `GalleryVerticalEnd` | Rounded.ViewDay | ui/AppIcons.kt:88 | ui/viewer/ViewerSheets.kt |
| `Glasses` | Rounded.AutoStories | ui/AppIcons.kt:89 | (not used) |
| `GripVertical` | Rounded.DragIndicator | ui/AppIcons.kt:90 | ui/ToolScreens.kt |
| `Hash` | Rounded.Tag | ui/AppIcons.kt:91 | ui/desk/SettingsScreen.kt, ui/sheets/SheetViewer.kt |
| `Heading` | Rounded.Title | ui/AppIcons.kt:92 | ui/notes/NoteEditor.kt, ui/viewer/WordEdit.kt |
| `Highlighter` | HighlighterGlyph | ui/AppIcons.kt:97 | ui/onboarding/Onboarding.kt, ui/viewer/QuickTools.kt, ui/viewer/Tools.kt, ui/viewer/ViewerOverlays.kt |
| `ImagePlus` | Rounded.AddPhotoAlternate | ui/AppIcons.kt:98 | ui/desk/SettingsScreen.kt, ui/notes/MindMap.kt, ui/notes/NoteEditor.kt, ui/viewer/Edit.kt, ui/viewer/PageMenu.kt |
| `Images` | Rounded.PhotoLibrary | ui/AppIcons.kt:99 | engine/DocumentTypes.kt, ui/desk/Common.kt, ui/desk/FilesScreen.kt, ui/home/CreateDock.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/ToolScreens.kt, ui/viewer/ViewerScreen.kt |
| `Info` | Rounded.Info | ui/AppIcons.kt:100 | ui/ClearApp.kt, ui/ToolScreens.kt |
| `Layers` | Rounded.Layers | ui/AppIcons.kt:101 | ui/desk/GlassMotionSettings.kt |
| `LayoutGrid` | Rounded.GridView | ui/AppIcons.kt:102 | ui/desk/Common.kt, ui/home/HomeScreen.kt, ui/viewer/Edit.kt, ui/viewer/QuickTools.kt |
| `Link` | Rounded.Link | ui/AppIcons.kt:103 | ui/ClearApp.kt |
| `List` | AutoMirrored.Rounded.List | ui/AppIcons.kt:104 | ui/viewer/Edit.kt, ui/viewer/WordEdit.kt |
| `ListChecks` | Rounded.Checklist | ui/AppIcons.kt:105 | ui/home/CreateDock.kt, ui/home/HomeScreen.kt |
| `Languages` | Rounded.Translate | ui/AppIcons.kt:106 | ui/viewer/ViewerOverlays.kt |
| `Network` | Rounded.AccountTree | ui/AppIcons.kt:107 | engine/DocumentTypes.kt, ui/home/Cards.kt, ui/home/CreateDock.kt, ui/notes/MindMap.kt, ui/notes/NoteEditor.kt |
| `Columns2` | Rounded.ViewColumn | ui/AppIcons.kt:108 | ui/viewer/ViewerSheets.kt |
| `Lock` | Rounded.Lock | ui/AppIcons.kt:109 | ui/ClearApp.kt, ui/ToolScreens.kt |
| `LockOpen` | Rounded.LockOpen | ui/AppIcons.kt:110 | preview/QuickPreview.kt, ui/ClearApp.kt, ui/ToolScreens.kt |
| `Maximize` | Rounded.OpenInFull | ui/AppIcons.kt:111 | ui/notes/MindMap.kt, ui/ToolScreens.kt |
| `Menu` | Rounded.Menu | ui/AppIcons.kt:112 | ui/viewer/Tools.kt |
| `MessageSquare` | Rounded.ChatBubble | ui/AppIcons.kt:113 | ui/desk/SettingsScreen.kt |
| `MessageSquarePlus` | Rounded.AddComment | ui/AppIcons.kt:114 | ui/viewer/PageMenu.kt, ui/viewer/ViewerOverlays.kt |
| `MessageSquareText` | AutoMirrored.Rounded.Comment | ui/AppIcons.kt:115 | ui/desk/Common.kt, ui/viewer/QuickTools.kt, ui/viewer/Tools.kt |
| `MessagesSquare` | Rounded.Forum | ui/AppIcons.kt:116 | ui/viewer/CommentList.kt, ui/viewer/ViewerSheets.kt |
| `Mic` | Rounded.Mic | ui/AppIcons.kt:117 | ui/home/CreateDock.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/viewer/ViewerOverlays.kt |
| `MicAudioLines` | Rounded.KeyboardVoice | ui/AppIcons.kt:118 | ui/viewer/Tools.kt |
| `Minus` | Rounded.Remove | ui/AppIcons.kt:119 | ui/ToolScreens.kt, ui/viewer/FillSign.kt, ui/viewer/ViewerSheets.kt, ui/viewer/ZoomButtons.kt |
| `Moon` | Rounded.DarkMode | ui/AppIcons.kt:120 | ui/desk/SettingsScreen.kt, ui/home/HomeScreen.kt, ui/notes/PhotoEditor.kt, ui/viewer/ViewerSheets.kt |
| `Palette` | Rounded.Palette | ui/AppIcons.kt:121 | ui/notes/MindMap.kt, ui/notes/PhotoEditor.kt, ui/viewer/FillSign.kt |
| `PanelsTopLeft` | Rounded.Preview | ui/AppIcons.kt:122 | ui/desk/SettingsScreen.kt |
| `Paperclip` | Rounded.AttachFile | ui/AppIcons.kt:123 | ui/viewer/ViewerSheets.kt |
| `Pause` | Rounded.Pause | ui/AppIcons.kt:124 | ui/viewer/ReadAloud.kt, ui/viewer/VoiceSheet.kt |
| `PenLine` | Rounded.Draw | ui/AppIcons.kt:125 | ui/home/HomeScreen.kt, ui/notes/PhotoEditor.kt, ui/viewer/QuickTools.kt, ui/viewer/Tools.kt, ui/viewer/ViewerSheets.kt |
| `Pencil` | Rounded.Edit | ui/AppIcons.kt:126 | ui/desk/FileMenu.kt, ui/desk/SettingsScreen.kt, ui/notes/MindMap.kt, ui/notes/PhotoEditor.kt, ui/ToolScreens.kt, ui/viewer/CommentList.kt, ui/viewer/CommentPanel.kt, ui/viewer/PageMenu.kt |
| `PencilOutline` | Outlined.Edit | ui/AppIcons.kt:127 | ui/home/DeskPages.kt |
| `Pin` | Rounded.PushPin | ui/AppIcons.kt:128 | ui/home/HomeScreen.kt, ui/notes/NoteEditor.kt |
| `Play` | Rounded.PlayArrow | ui/AppIcons.kt:129 | ui/viewer/ReadAloud.kt, ui/viewer/VoiceSheet.kt |
| `Plus` | Rounded.Add | ui/AppIcons.kt:130 | ui/notes/MindMap.kt, ui/notes/NoteEditor.kt, ui/notes/PhotoEditor.kt, ui/ToolScreens.kt, ui/viewer/DigitalSign.kt, ui/viewer/FillSign.kt, ui/viewer/ZoomButtons.kt |
| `Printer` | Rounded.Print | ui/AppIcons.kt:131 | ui/desk/FileMenu.kt, ui/sheets/SheetViewer.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `RectangleHorizontal` | Rounded.CropLandscape | ui/AppIcons.kt:132 | ui/viewer/FillSign.kt |
| `Redo2` | AutoMirrored.Rounded.Redo | ui/AppIcons.kt:133 | ui/notes/MindMap.kt, ui/sheets/SheetViewer.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerSheets.kt, ui/viewer/WordEdit.kt |
| `RotateCcw` | Rounded.RotateLeft | ui/AppIcons.kt:134 | ui/desk/GlassMotionSettings.kt, ui/viewer/Edit.kt, ui/viewer/PagesScreen.kt, ui/viewer/ReadAloud.kt, ui/viewer/VoiceSheet.kt |
| `RotateCw` | Rounded.RotateRight | ui/AppIcons.kt:135 | ui/desk/FilesScreen.kt, ui/notes/PhotoEditor.kt, ui/viewer/Edit.kt, ui/viewer/PagesScreen.kt, ui/viewer/ReadAloud.kt |
| `Save` | Rounded.Save | ui/AppIcons.kt:136 | ui/viewer/PagesScreen.kt |
| `ScanText` | Rounded.DocumentScanner | ui/AppIcons.kt:137 | ui/desk/Common.kt, ui/onboarding/Onboarding.kt, ui/viewer/FillSign.kt, ui/viewer/PageMenu.kt, ui/viewer/QuickTools.kt |
| `ScrollText` | AutoMirrored.Rounded.Article | ui/AppIcons.kt:138 | ui/desk/SettingsScreen.kt |
| `Search` | Rounded.Search | ui/AppIcons.kt:139 | ui/desk/FilesScreen.kt, ui/desk/SettingsScreen.kt, ui/home/CreateDock.kt, ui/sheets/SheetViewer.kt, ui/viewer/ViewerBars.kt |
| `Send` | AutoMirrored.Rounded.Send | ui/AppIcons.kt:140 | ui/viewer/CommentPanel.kt, ui/viewer/ViewerOverlays.kt |
| `Settings` | Rounded.Settings | ui/AppIcons.kt:141 | ui/desk/Common.kt, ui/desk/SettingsScreen.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/viewer/ViewerSheets.kt |
| `Shapes` | Rounded.Category | ui/AppIcons.kt:142 | ui/viewer/Tools.kt |
| `Share2` | Rounded.Share | ui/AppIcons.kt:143 | preview/QuickPreview.kt, ui/desk/FileMenu.kt, ui/desk/FilesScreen.kt, ui/notes/NoteEditor.kt, ui/sheets/SheetViewer.kt, ui/viewer/PagesScreen.kt, ui/viewer/ViewerBars.kt |
| `ShieldCheck` | Rounded.VerifiedUser | ui/AppIcons.kt:144 | ui/onboarding/Onboarding.kt, ui/viewer/DigitalSign.kt, ui/viewer/FillSign.kt, ui/viewer/ViewerSheets.kt |
| `Signature` | Rounded.Gesture | ui/AppIcons.kt:145 | ui/desk/Common.kt, ui/onboarding/Onboarding.kt, ui/viewer/DigitalSign.kt, ui/viewer/FillSign.kt, ui/viewer/PageMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerSheets.kt |
| `Accessibility` | Rounded.Accessibility | ui/AppIcons.kt:146 | ui/viewer/ViewerSheets.kt |
| `SlidersHorizontal` | Rounded.Tune | ui/AppIcons.kt:147 | preview/QuickPreview.kt, ui/desk/GlassMotionSettings.kt, ui/desk/SettingsScreen.kt, ui/home/HomeScreen.kt, ui/notes/PhotoEditor.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerSheets.kt |
| `Smartphone` | Rounded.Smartphone | ui/AppIcons.kt:148 | ui/desk/FilesScreen.kt, ui/desk/SettingsScreen.kt |
| `Sparkles` | Rounded.AutoAwesome | ui/AppIcons.kt:149 | ui/desk/GlassMotionSettings.kt, ui/desk/SettingsScreen.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/notes/PhotoEditor.kt, ui/onboarding/Onboarding.kt, ui/ToolScreens.kt, widget/WidgetPickActivity.kt |
| `Speech` | Rounded.RecordVoiceOver | ui/AppIcons.kt:151 | ui/desk/Common.kt, ui/desk/FileMenu.kt, ui/viewer/PageMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerOverlays.kt, ui/viewer/ViewerSheets.kt |
| `Square` | Rounded.CheckBoxOutlineBlank | ui/AppIcons.kt:152 | ui/viewer/ReadAloud.kt, ui/viewer/VoiceSheet.kt |
| `SquarePen` | Rounded.EditNote | ui/AppIcons.kt:153 | ui/home/CreateDock.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt |
| `SquareTerminal` | Rounded.Terminal | ui/AppIcons.kt:154 | ui/desk/SettingsScreen.kt |
| `Star` | Rounded.Star | ui/AppIcons.kt:155 | ui/desk/FileMenu.kt, ui/home/Cards.kt, ui/viewer/ViewerSheets.kt |
| `StarOutline` | Rounded.StarBorder | ui/AppIcons.kt:156 | ui/desk/FileMenu.kt |
| `Strikethrough` | Rounded.FormatStrikethrough | ui/AppIcons.kt:157 | ui/viewer/Tools.kt, ui/viewer/ViewerOverlays.kt |
| `Sun` | Rounded.LightMode | ui/AppIcons.kt:158 | ui/desk/SettingsScreen.kt, ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/notes/PhotoEditor.kt |
| `TextCursorInput` | Rounded.TextFields | ui/AppIcons.kt:159 | ui/desk/SettingsScreen.kt |
| `Trash2` | Rounded.Delete | ui/AppIcons.kt:160 | ui/desk/FileMenu.kt, ui/desk/FilesScreen.kt, ui/home/HomeScreen.kt, ui/notes/MindMap.kt, ui/notes/NoteEditor.kt, ui/notes/PhotoEditor.kt, ui/sheets/SheetViewer.kt, ui/ToolScreens.kt, ui/viewer/CommentList.kt, ui/viewer/CommentPanel.kt, ui/viewer/DigitalSign.kt, ui/viewer/Edit.kt, ui/viewer/FillSign.kt, ui/viewer/PagesScreen.kt, ui/viewer/ViewerSheets.kt, ui/viewer/VoiceSheet.kt |
| `TriangleAlert` | Rounded.Warning | ui/AppIcons.kt:161 | ui/viewer/DigitalSign.kt |
| `Type` | Rounded.TextFields | ui/AppIcons.kt:162 | engine/DocumentTypes.kt, ui/desk/Common.kt, ui/notes/PhotoEditor.kt, ui/ToolScreens.kt, ui/viewer/Edit.kt, ui/viewer/PageMenu.kt, ui/viewer/QuickTools.kt, ui/viewer/Tools.kt, ui/viewer/WordEdit.kt |
| `Underline` | Rounded.FormatUnderlined | ui/AppIcons.kt:163 | ui/viewer/Tools.kt, ui/viewer/ViewerOverlays.kt, ui/viewer/WordEdit.kt |
| `Undo2` | AutoMirrored.Rounded.Undo | ui/AppIcons.kt:164 | ui/notes/MindMap.kt, ui/notes/PhotoEditor.kt, ui/sheets/SheetViewer.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerSheets.kt, ui/viewer/WordEdit.kt |
| `UserRound` | Rounded.Person | ui/AppIcons.kt:165 | ui/ClearApp.kt, ui/desk/SettingsScreen.kt, ui/home/DeskPages.kt, ui/onboarding/Onboarding.kt |
| `Volume2` | AutoMirrored.Rounded.VolumeUp | ui/AppIcons.kt:166 | (not used) |
| `Wrench` | Rounded.Build | ui/AppIcons.kt:167 | ui/home/DeskPages.kt, ui/home/HomeScreen.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerBars.kt |
| `X` | Rounded.Close | ui/AppIcons.kt:168 | preview/QuickPreview.kt, ui/Components.kt, ui/desk/FilesScreen.kt, ui/home/CreateDock.kt, ui/notes/NoteEditor.kt, ui/notes/PhotoEditor.kt, ui/sheets/SheetViewer.kt, ui/viewer/FillSign.kt, ui/viewer/PresentMode.kt, ui/viewer/QuickTools.kt, ui/viewer/ViewerBars.kt, ui/viewer/ViewerScreen.kt, ui/viewer/ViewerSheets.kt |

Duplicates (same Material glyph under two names): `Circle`/`CircleDashed` (RadioButtonUnchecked), `FilePlus`/
`FilePlus2` (NoteAdd), `FileStack`/`Files` (FileCopy), `FileLock2`/`Lock` (Lock), `FilePenLine`/`SquarePen`
(EditNote), `Ellipsis`/`MoreHorizontal` (MoreHoriz), `ExternalLink`/`ArrowUpRight` (OpenInNew), `BookOpen`/
`Glasses` (AutoStories), `Moon`/`Shadows` (DarkMode), `TextCursorInput`/`Type` (TextFields), `ColumnsAdd`/
`Columns2` (ViewColumn) — see the table rows for lines.

## Rust port notes

rust-glass `icon.rs` has a built-in vector icon set on a 24×24 grid rasterized at the exact pixel size
(`D:\glass\rust-glass\crates\rust-glass\src\icon.rs:1-24`). MISSING: the Material Symbols Rounded glyphs above
(the app uses Material, not Lucide, on screen). Port each by its Material name (Apache-2.0 SVGs), plus the custom
Highlighter path (`ui/AppIcons.kt:179-183`) and BackArrow path (`ui/glass/Buttons.kt:317`). Keep RTL mirroring
for the AutoMirrored ones only.
