<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/banner-light.svg" />
  <img alt="Live Subtitle Translator: live, translated subtitles for any app or browser tab on Windows" src="docs/assets/banner-dark.svg" width="100%" />
</picture>

<br />

[![Windows 10 | 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&logo=windows11&logoColor=white)](#-requirements)
[![Latest release](https://img.shields.io/github/v/release/berattmenekse/live-subtitle-translator?style=flat-square&color=ff8a3d&label=release)](https://github.com/berattmenekse/live-subtitle-translator/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/berattmenekse/live-subtitle-translator/total?style=flat-square&color=ffc861)](https://github.com/berattmenekse/live-subtitle-translator/releases)
[![Rust](https://img.shields.io/badge/Rust-stable-b7410e?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24c8db?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![License: MIT](https://img.shields.io/badge/license-MIT-3ecf8e?style=flat-square)](LICENSE)

**[Download](#-download)** · **[Features](#-features)** · **[Quick start](#-quick-start)** · **[How it works](#-how-it-works)** · **[Build](#-building-from-source)**

</div>

<br />

Watching a lecture or a course that only has English narration? Pick the
window, a browser tab, a course app or a video player, choose your language,
and translated subtitles appear on top of everything while the audio plays.

<p align="center">
  <img src="docs/assets/demo-horizontal.png" alt="A lecture video with a Turkish subtitle bar at the bottom and the English original under it" width="88%" />
  <br />
  <sub>Illustration of the subtitle bar over a lecture video, with the original sentence under the translation.</sub>
</p>

## ✨ Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🎯 One window, not the whole PC</h3>
      Pick whole apps or single browser tabs. Only the window in front is
      listened to, and the subtitles follow you when you switch.
    </td>
    <td width="50%" valign="top">
      <h3>🔒 Speech stays on your PC</h3>
      Recognition runs locally with
      <a href="https://github.com/k2-fsa/sherpa-onnx">sherpa-onnx</a>.
      Audio is never uploaded; only the recognized text is translated.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>🌍 6 spoken languages, 30+ targets</h3>
      Understands English, Chinese, Spanish, French, Russian and Bengali, and
      translates into 30+ languages for free, no account or API key.
    </td>
    <td valign="top">
      <h3>🎨 Subtitles your way</h3>
      Horizontal bar or vertical side panel, drag anywhere, any installed font
      with a live preview, or your own font files.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>⏪ Look back without pausing</h3>
      <kbd>Ctrl</kbd> + middle click opens the last sentences (5 to 200) while
      new ones keep coming. Optional daily text file with every translation.
    </td>
    <td valign="top">
      <h3>🪶 Light on resources</h3>
      Native Rust core, one CPU thread for recognition, bounded queues, and
      components that start only when needed and are released when idle.
    </td>
  </tr>
</table>

## 📸 Screenshots

<table>
  <tr>
    <td width="33%"><img src="docs/assets/settings-overview-dark.png" alt="Overview page in the dark theme" /></td>
    <td width="33%"><img src="docs/assets/settings-subtitles-light.png" alt="Subtitle appearance page with live preview in the light theme" /></td>
    <td width="33%"><img src="docs/assets/settings-interface-dark.png" alt="Interface page with language, theme and color settings" /></td>
  </tr>
  <tr>
    <td align="center"><sub><b>Overview</b> · status, language pair and a getting-started checklist</sub></td>
    <td align="center"><sub><b>Subtitles</b> · live preview of every change</sub></td>
    <td align="center"><sub><b>Interface</b> · 12 languages, light/dark theme, every color editable</sub></td>
  </tr>
</table>

<p align="center">
  <img src="docs/assets/demo-vertical.png" alt="A lecture video with a vertical subtitle panel on the right, newest sentence at the bottom" width="88%" />
  <br />
  <sub>The vertical panel: sentences move up as new ones arrive at the bottom.</sub>
</p>

## 📥 Download

Grab the latest version from **[Releases](https://github.com/berattmenekse/live-subtitle-translator/releases/latest)**.

| File | Choose it when |
| :-- | :-- |
| `LiveSubtitleTranslator_<version>_x64-setup.exe` | You want a normal installation with a Start menu entry. Installs WebView2 if it is missing. |
| `LiveSubtitleTranslator_<version>_x64_portable.exe` | You want to run it without installing. Needs the WebView2 Runtime (built into Windows 11). |

> [!WARNING]
> The files are not digitally signed yet. **SmartScreen** may show
> *"Windows protected your PC"*: choose **More info → Run anyway**.
> If **Smart App Control** is turned on, Windows blocks unsigned apps and this
> one will not start.

### 📋 Requirements

- Windows 10 version 2004 (build 19041) or newer, 64-bit. The per-application audio capture API does not exist on older versions.
- Internet connection for translation and for the one-time speech model download (about 55 MB).

## 🚀 Quick start

1. **Open the app.** It lives in the system tray; click the tray icon to open the settings.
2. **Translation** page: pick the language that is spoken in the video, download its speech model, and choose the language to translate into.
3. **Sources** page: add an app with **Whole app**, or a single window or browser tab with **This tab**.
4. Turn the switch on and bring that window to the front. Subtitles appear as soon as someone speaks.

> [!TIP]
> A tab is matched by its window title. Shorten the saved title, for example to
> `Udemy`, so it keeps matching when the page inside the tab changes.

## ⌨️ Shortcuts and controls

| Action | How |
| :-- | :-- |
| Show earlier sentences | <kbd>Ctrl</kbd> + middle click while subtitles are on screen |
| Scroll through them | Mouse wheel over the subtitles |
| Close the history | The same shortcut again, or **Close** |
| Move the subtitles | **Subtitles → Move subtitles**, then drag the box |
| Turn translation on or off | The switch in the app, or the tray menu |

The history key can be changed to <kbd>Shift</kbd> or <kbd>Ctrl</kbd> + <kbd>Shift</kbd>
under **History**, in case it collides with another application. Wheel turns
while the key is held are not passed on, so browsers do not zoom.

<details>
<summary><b>Why does a browser tab stop when I switch to another tab?</b></summary>

<br />

Windows plays the sound of every tab of a browser from the same process, so
audio cannot be split per tab. The app listens to the browser only while a
selected tab is the active tab of the window in front. With **Keep listening
in other apps** turned on, subtitles keep running while a *different*
application, such as your notes, is in front.

</details>

## 🔒 Privacy

| Stays on your PC | Leaves your PC |
| :-- | :-- |
| 🎧 Audio and speech recognition | 📝 Recognized **text**, sent to the translation service you choose |
| ⚙️ Settings, speech models, imported fonts | ⬇️ The speech model download from the sherpa-onnx releases |
| 💾 Saved translations (only if you turn saving on) | |

> [!IMPORTANT]
> **About the default translation service.** "Google Translate" uses the free
> endpoint that Google's own web widgets call. It is not an official, documented
> API: it needs no key and is fast, but Google may limit or change it at any
> time, and heavy use can be temporarily blocked. **MyMemory** is an official
> free API, but its daily limit (a few thousand characters without an account)
> runs out after a few minutes of a lecture. Choose the service under
> **Translation → Translation service**. If the chosen service stops
> responding, the app switches to the other one by itself, shows a notice,
> and tries the chosen service again after five minutes.

> [!NOTE]
> No accounts, no API keys, no analytics. Settings are stored in
> `%APPDATA%\io.github.livesubtitletranslator.app`, models and fonts in
> `%LOCALAPPDATA%\io.github.livesubtitletranslator.app`, saved translations in
> `Documents\Live Subtitle Translator` unless you choose another folder.

## 🧠 How it works

Each stage runs on its own thread, connected by bounded queues. Nothing runs
until translation is switched on, and the speech model is released after a
while without audio.

```mermaid
flowchart LR
    F["🪟 Focus watcher<br/>foreground window events"] --> E{{"⚙️ Engine"}}
    E --> C["🎧 Audio capture<br/>WASAPI process loopback"]
    C --> A["🗣️ Speech recognition<br/>sherpa-onnx, local"]
    A --> E
    E --> T["🌍 Translator<br/>Google / MyMemory"]
    T --> E
    E --> O["💬 Subtitle overlay"]
    E --> S["💾 Daily text file<br/>optional"]
```

<details>
<summary><b>Project structure</b></summary>

<br />

| Path | Responsibility |
| :-- | :-- |
| `src-tauri/src/engine.rs` | Owns runtime state, starts and stops components |
| `src-tauri/src/focus.rs` | Foreground window tracking and the history shortcut |
| `src-tauri/src/capture.rs` | Captures the audio of one process tree |
| `src-tauri/src/asr.rs` | Streaming speech recognition |
| `src-tauri/src/translate.rs` | Translation providers and request worker |
| `src-tauri/src/models.rs` | Speech model catalog and download |
| `src-tauri/src/overlay.rs` | Subtitle window placement, history and edit mode |
| `src-tauri/src/fonts.rs` | Installed font list (DirectWrite) and imported fonts |
| `src-tauri/src/transcript.rs` | Writes translations to daily text files |
| `src-tauri/src/settings.rs` | Persistent settings |
| `ui/` | Settings and overlay pages, plain HTML/CSS/JS without a build step |
| `ui/locales/` | One file per interface language |
| `ui/theme.js` | Interface colors and their light and dark defaults |

</details>

<details>
<summary><b>Adding a translation provider</b></summary>

<br />

Implement `TranslationProvider` in `translate.rs`, add a variant to
`ProviderKind` in `settings.rs`, map it in `provider_for`, and add an
`<option>` to the provider list in `ui/index.html`.

</details>

## 🔧 Building from source

<details>
<summary><b>Prerequisites and commands</b></summary>

<br />

- [Rust](https://rustup.rs) (stable, MSVC toolchain)
- Visual Studio 2022 Build Tools with the *Desktop development with C++* workload
- [Node.js](https://nodejs.org), only to run the Tauri CLI through `npx`

```powershell
cd src-tauri
cargo run                   # debug build
cd ..
.\scripts\build-release.ps1   # optimized build and NSIS installer
```

`build-release.ps1` removes the build machine's folder paths (which include
the Windows user name) from the executable, so use it for anything you share.

The first build downloads the prebuilt sherpa-onnx libraries (about 60 MB).

```powershell
cargo test                  # unit tests
cargo test -- --ignored     # network and model tests, downloads data
```

> [!IMPORTANT]
> Windows **Smart App Control** blocks unsigned executables, including the ones
> you build yourself. Turn it off to run local builds.

</details>

## 🌐 Interface languages

English · 中文 · हिन्दी · Español · Français · العربية · বাংলা · Português · Русский · اردو · Bahasa Indonesia · Türkçe

On first start the app uses your Windows display language when it is one of
these, and English otherwise. It also translates into that language when it is
a supported target. You can change both at any time; the language is only read
on your computer.

Translations live in [`ui/locales/`](ui/locales). To add a language, copy
`en.js`, translate it and follow the steps at the top of
[`ui/i18n.js`](ui/i18n.js).

## 🧩 Speech models and their licenses

Models are not part of the app. They are downloaded on request from the
[sherpa-onnx releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models),
checked against their published SHA-256 checksum before they are installed,
and are covered by their own licenses:

| Language | Model | Source | License |
| :-- | :-- | :-- | :-- |
| English | Kroko | [Banafo/Kroko-ASR](https://huggingface.co/Banafo/Kroko-ASR) | CC-BY-SA (community models) |
| English | Zipformer 20M, Zipformer | [k2-fsa / icefall](https://github.com/k2-fsa/icefall) | Apache-2.0 |
| Chinese | Zipformer | [icefall multi-zh-hans](https://huggingface.co/yuekai/icefall-asr-multi-zh-hans-zipformer-large) | Not stated by the author |
| Spanish, French | Kroko | [Banafo/Kroko-ASR](https://huggingface.co/Banafo/Kroko-ASR) | CC-BY-SA (community models) |
| Russian | Vosk small streaming | [alphacep](https://huggingface.co/alphacep/vosk-model-small-streaming-ru) | Apache-2.0 |
| Bengali | Vosk small streaming | [alphacep](https://huggingface.co/alphacep/vosk-model-small-streaming-bn) | Apache-2.0 |

Speech recognition is powered by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)
(Apache-2.0) and [ONNX Runtime](https://onnxruntime.ai) (MIT).

## 🤝 Contributing

Bug reports, translations and pull requests are welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md) for how to build and test, and
[SECURITY.md](SECURITY.md) for reporting security issues privately.

## 📄 License

[MIT](LICENSE). The app includes third-party software under its own licenses,
listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), which the installer
also places next to the app.
