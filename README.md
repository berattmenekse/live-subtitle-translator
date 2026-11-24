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
- **Fully adjustable subtitles.** Position (drag anywhere), width, font,
  size, colors, background opacity, number of lines, original text.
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
5. **Subtitle appearance:** adjust the look, or press **Move subtitles** and
   drag the box to any place on the screen.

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
  speech models in `%LOCALAPPDATA%\io.github.livesubtitletranslator.app\models`.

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
| `ui/` | Settings and overlay pages (plain HTML/CSS/JS, no build step) |

### Adding a translation provider

Implement `TranslationProvider` in `translate.rs`, add a variant to
`ProviderKind` in `settings.rs`, map it in `provider_for`, and add an
`<option>` to the provider list in `ui/index.html`.

## License

MIT. Speech models are downloaded from the
[sherpa-onnx releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models)
and are covered by their own licenses.
