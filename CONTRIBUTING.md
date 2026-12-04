# Contributing

Thanks for helping! Bug reports, translations of the interface and pull
requests are all welcome.

## Reporting a bug

Open an issue with the **Bug report** template. The most useful details are
the Windows version, the app version (shown in the installer name and in
*Settings → Apps*), what you expected, and what happened instead.

Security problems should not be reported in public issues; see
[SECURITY.md](SECURITY.md).

## Development setup

- Windows 10 (2004) or 11, 64-bit
- [Rust](https://rustup.rs), stable, MSVC toolchain
- Visual Studio 2022 Build Tools with *Desktop development with C++*
- [Node.js](https://nodejs.org), only for the Tauri CLI through `npx`

```powershell
cd src-tauri
cargo run                              # debug build
cargo clippy --all-targets             # lints, must be clean
cargo test                             # unit tests
cargo test -- --ignored                # tests that download models or call the translators
```

Build releases from the repository root with the script below. A plain
`npx @tauri-apps/cli build` works too, but Rust then stores your local folder
paths, including your Windows user name, inside the executable.

```powershell
.\scripts\build-release.ps1          # release build and NSIS installer
```

> Windows **Smart App Control** blocks executables it does not know, which
> includes everything you build locally. Turn it off for development.

The interface (`ui/`) is plain HTML, CSS and JavaScript without a build step.

## Code style

- Code, comments and commit messages are in English.
- Comments explain *why* something is done when it is not obvious, not *what*
  the next line does. Prefer clear names over comments.
- Keep the app light: no polling loops, bounded queues, components that start
  only when needed and stop when idle.
- Run `cargo clippy --all-targets` and `cargo test` before opening a pull request.

## Common changes

**Translate the interface.** Copy `ui/locales/en.js` to a new file, translate
the values, then follow the steps at the top of `ui/i18n.js`.

**Add a translation service.** Implement `TranslationProvider` in
`src-tauri/src/translate.rs`, add a variant to `ProviderKind` in
`src-tauri/src/settings.rs`, map it in `provider_for`, and add an `<option>`
to the provider list in `ui/index.html`.

**Add a speech model.** Add an entry to `CATALOG` in
`src-tauri/src/models.rs` (streaming transducer models from the sherpa-onnx
`asr-models` release) with the SHA-256 of its `.tar.bz2` archive (shown as
"digest" in the GitHub release API, or computed with `Get-FileHash`), and
test it with
`$env:LST_MODEL_DIR="<model folder>"; cargo test recognizes_sample_wav -- --ignored --nocapture`.

**Dependencies changed?** Regenerate the license list with
`python scripts/third_party_notices.py`.

## Pull requests

- Keep each pull request focused on one change.
- Describe what changes for the user and how you tested it.
- Screenshots help for interface changes, in the light and the dark theme.
