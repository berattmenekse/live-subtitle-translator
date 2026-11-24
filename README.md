# Live Subtitle Translator

Live, translated subtitles for any audio playing on Windows.

Watching a lecture or a course that only has English narration? Pick the
window (a browser tab, a course app, a video player), choose your language,
and translated subtitles appear on top of everything while the audio plays.

- **Per window / per tab sources.** Select whole applications or single
  browser tabs. Audio is captured only from the window you are looking at,
  switching follows you instantly.
- **Local speech recognition.** Speech is recognized on your machine with
  [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx). No audio ever leaves
  your computer.
- **Free translation.** Recognized text is translated by a free online
  service (Google Translate web endpoint or MyMemory). Providers are pluggable.
- **Fully adjustable subtitles.** A horizontal bar or a vertical side panel,
  position (drag anywhere), size, colors, background opacity, number of lines,
  original text. Any installed font with a live preview, or your own font
  files (TTF, OTF, WOFF, WOFF2).
- **History.** Hold `Ctrl` (or `Shift`, or `Ctrl` + `Shift`) and click the
  middle mouse button to scroll through earlier sentences while the subtitles
  keep running.
- **Save to file.** Optionally write every translated sentence, with its time
  and the original text, to one text file per day.
- **Light and dark theme, your own colors.** Follow Windows or pick a theme,
  and change any of the 13 interface colors; every color is listed with the
  places it is used. Colors are kept separately for the light and dark theme.
- **12 interface languages.** English, 中文, हिन्दी, Español, Français,
  العربية, বাংলা, Português, Русский, اردو, Bahasa Indonesia and Türkçe.
- **Light on resources.** Native Rust core, one CPU thread for recognition,
  bounded queues everywhere, components start only when needed and are
  released when idle.

## Requirements

- Windows 10 version 2004 (build 19041) or newer, 64-bit.
  The per-application audio capture API does not exist on older versions.
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 11; the installer
  downloads it on Windows 10 if missing).
- An internet connection for translation.

## Usage

1. Start the app. It lives in the system tray; click the tray icon to open
   the settings.
2. **Language:** download a speech model (about 55 MB for the recommended
   one) and pick the language to translate into.
3. **Audio sources:** in the *Open windows* list, add an app with
   **Whole app**, or a single window / browser tab with **This tab**. The tab
   rule matches the window title, you can shorten it (for example to `Udemy`)
   so it keeps matching when the page changes.
4. Turn on the switch at the top. Bring a selected window to the front and
   subtitles appear as soon as someone speaks.
5. **Subtitle appearance:** choose a horizontal bar or a vertical panel,
   adjust the look, or press **Move subtitles** and drag the box to any place
   on the screen. Click the font name to open the font picker; **Add font
   file…** imports your own font. Imported fonts are only used by this app,
   they are not installed into Windows.
6. **History and saving:** set how many sentences the history keeps (5 to
   200, default 20) and turn on **Save translations to a file** if you want a
   written record.

### History shortcut

While the subtitles are on screen, `Ctrl` + middle click opens the list of
earlier sentences. Scroll it with the mouse wheel; new sentences keep arriving
at the bottom. The same shortcut again, or the **Close** button, closes it.

- The key can be changed to `Shift` or `Ctrl` + `Shift` under
  *History and saving*, in case it collides with another application.
- The click is not passed on to the application under the mouse, and wheel
  turns are held back until the key is released, so browsers do not zoom
  (`Ctrl` + wheel) when the wheel moves while it is pressed.
- The shortcut is only active while translation is enabled.

### How tab selection works

Windows mixes the sound of all tabs of a browser in the same process, so audio
cannot be split per tab. Instead, the app listens to the browser only while a
selected tab is the active tab of the foreground window. If you switch to an
unselected tab in the same browser, the subtitles stop.

With **Keep listening in other apps** enabled, subtitles keep running while a
different application (for example your note taking app) is in front.

## Privacy

- Audio is processed locally and never uploaded.
- Recognized **text** is sent to the selected translation service.
- Settings are stored in `%APPDATA%\io.github.livesubtitletranslator.app`,
  speech models and imported fonts in
  `%LOCALAPPDATA%\io.github.livesubtitletranslator.app\models` and `\fonts`.
- Saved translations go to `Documents\Live Subtitle Translator` unless you
  choose another folder. Nothing is saved unless you turn the option on.

## Building from source

Prerequisites:

- [Rust](https://rustup.rs) (stable, MSVC toolchain)
- Visual Studio 2022 Build Tools with the *Desktop development with C++*
  workload
- [Node.js](https://nodejs.org) (only to run the Tauri CLI through `npx`)

```powershell
cd src-tauri
cargo run                 # debug build
npx @tauri-apps/cli build # optimized build and NSIS installer
```

The first build downloads the prebuilt sherpa-onnx libraries (about 60 MB).

Tests:

```powershell
cargo test                # unit tests
cargo test -- --ignored   # network / model tests (downloads data)
```

> **Smart App Control:** if Windows Smart App Control is enabled, it blocks
> unsigned executables, including the ones built locally and unsigned release
> builds of this app. Turn it off, or use a signed build.

## Architecture

```
focus watcher ──► engine ──► capture (WASAPI process loopback, 16 kHz mono)
                    ▲              │
                    │              ▼
                    ├──── speech recognizer (sherpa-onnx, local)
                    ├──── translator (online provider)
                    ▼
                 overlay window (subtitles)
```

| File | Responsibility |
| --- | --- |
| `src-tauri/src/engine.rs` | Owns runtime state, starts and stops components |
| `src-tauri/src/focus.rs` | Foreground window tracking (event hooks, no polling) |
| `src-tauri/src/capture.rs` | Captures the audio of one process tree |
| `src-tauri/src/asr.rs` | Streaming speech recognition |
| `src-tauri/src/translate.rs` | Translation providers and request worker |
| `src-tauri/src/models.rs` | Speech model catalog and download |
| `src-tauri/src/overlay.rs` | Subtitle window placement and edit mode |
| `src-tauri/src/settings.rs` | Persistent settings |
| `src-tauri/src/fonts.rs` | Installed font list (DirectWrite) and imported fonts |
| `src-tauri/src/transcript.rs` | Writes translations to daily text files |
| `ui/` | Settings and overlay pages (plain HTML/CSS/JS, no build step) |
| `ui/locales/` | One file per interface language |
| `ui/theme.js` | Interface colors and their light/dark defaults |

### Adding a translation provider

Implement `TranslationProvider` in `translate.rs`, add a variant to
`ProviderKind` in `settings.rs`, map it in `provider_for`, and add an
`<option>` to the provider list in `ui/index.html`.

## License

MIT. Speech models are downloaded from the
[sherpa-onnx releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models)
and are covered by their own licenses.
