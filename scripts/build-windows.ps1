# Build and check Pungkas on Windows.
#
#   .\scripts\build-windows.ps1            # tests + release build
#   .\scripts\build-windows.ps1 -Run       # build, then start the app
#   .\scripts\build-windows.ps1 -SkipTests # build only
#
# Requires Rust with the MSVC target (rustup default on Windows) and the
# Visual Studio C++ build tools for the linker and rc.exe.

[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found. Install Rust from https://rustup.rs and reopen the terminal."
}

Write-Host "== toolchain" -ForegroundColor Cyan
rustc --version
cargo --version

if (-not $SkipTests) {
    Write-Host "== tests" -ForegroundColor Cyan
    cargo test --workspace
    if ($LASTEXITCODE -ne 0) { throw "tests failed" }
}

Write-Host "== release build" -ForegroundColor Cyan
cargo build --release -p pungkas-app
if ($LASTEXITCODE -ne 0) { throw "build failed" }

$exe = Join-Path $root "target\release\pungkas.exe"
if (-not (Test-Path $exe)) { throw "missing $exe" }

$info = Get-Item $exe
Write-Host ""
Write-Host "built $($info.FullName)" -ForegroundColor Green
Write-Host ("size    {0:N0} bytes" -f $info.Length)
Write-Host ("version {0}" -f $info.VersionInfo.FileVersion)
Write-Host ("icon    {0}" -f $(if ($info.VersionInfo.FileDescription) { "embedded" } else { "missing" }))

if ($Run) {
    Write-Host "== starting" -ForegroundColor Cyan
    Start-Process $exe
}
