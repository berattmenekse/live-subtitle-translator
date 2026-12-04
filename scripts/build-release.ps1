# Builds the release executable and the NSIS installer.
#
# Rust stores source file paths in the binary for panic messages. A plain build
# therefore contains the build machine's folders, including the Windows user
# name (C:\Users\<name>\.cargo\...). This script rewrites those prefixes to "~"
# and "src" while compiling, so published binaries reveal nothing about the
# machine they were built on.
#
# Usage, from the repository root:
#     .\scripts\build-release.ps1

# The Tauri CLI writes progress to stderr; with "Stop", Windows PowerShell 5.1
# would treat that as an error. Failures are checked with $LASTEXITCODE.
$ErrorActionPreference = "Continue"

$repo = (Resolve-Path "$PSScriptRoot\..").Path
$userHome = $env:USERPROFILE

# CARGO_ENCODED_RUSTFLAGS takes precedence over .cargo/config.toml, so the
# static C runtime flag from there is repeated here. Arguments are separated by
# the 0x1F character, which keeps paths with spaces intact. When several
# prefixes match, the last one wins, so the more specific repository path comes
# after the home folder.
$flags = @(
    "-C", "target-feature=+crt-static",
    "--remap-path-prefix=$userHome=~",
    "--remap-path-prefix=$repo=src"
)
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F

Push-Location "$repo\src-tauri"
try {
    npx --yes @tauri-apps/cli@2 build
    if ($LASTEXITCODE -ne 0) { throw "build failed" }
}
finally {
    Pop-Location
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
}

# Fail loudly if any path still points into the user's home folder.
$exe = "$repo\src-tauri\target\release\live-subtitle-translator.exe"
$bytes = [System.IO.File]::ReadAllBytes($exe)
$text = [System.Text.Encoding]::ASCII.GetString($bytes)
if ($text.IndexOf($userHome, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
    throw "The executable still contains '$userHome'."
}
Write-Host "Built $exe without local paths."
