# Build and check Pungkas on Windows.
#
#   .\scripts\build-windows.ps1                 # x64 + x86 tests and release builds
#   .\scripts\build-windows.ps1 -Arch x86       # 32-bit only
#   .\scripts\build-windows.ps1 -Arch x64 -Run  # build x64, then start it
#   .\scripts\build-windows.ps1 -SkipTests      # build only
#
# Requires Rust with the MSVC targets and the Visual Studio C++ build tools
# for the linker and rc.exe.

[CmdletBinding()]
param(
    [switch]$Run,
    [switch]$SkipTests,
    [ValidateSet("x64", "x86", "both")]
    [string]$Arch = "both"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found. Install Rust from https://rustup.rs and reopen the terminal."
}

$targets = @(switch ($Arch) {
    "x64" { "x86_64-pc-windows-msvc" }
    "x86" { "i686-pc-windows-msvc" }
    default { "x86_64-pc-windows-msvc"; "i686-pc-windows-msvc" }
})

if ($Run -and $targets.Count -ne 1) {
    throw "Use -Arch x64 or -Arch x86 together with -Run."
}

Write-Host "== toolchain" -ForegroundColor Cyan
rustc --version
cargo --version

if (-not $SkipTests) {
    foreach ($target in $targets) {
        Write-Host "== tests ($target)" -ForegroundColor Cyan
        cargo test --workspace --target $target
        if ($LASTEXITCODE -ne 0) { throw "tests failed for $target" }
    }
}

$built = @()
foreach ($target in $targets) {
    Write-Host "== release build ($target)" -ForegroundColor Cyan
    cargo build --release -p pungkas-app --target $target
    if ($LASTEXITCODE -ne 0) { throw "build failed for $target" }

    $exe = Join-Path $root "target\$target\release\pungkas.exe"
    if (-not (Test-Path $exe)) { throw "missing $exe" }
    $built += $exe

    $info = Get-Item $exe
    Write-Host ""
    Write-Host "built $($info.FullName)" -ForegroundColor Green
    Write-Host ("size    {0:N0} bytes" -f $info.Length)
    Write-Host ("version {0}" -f $info.VersionInfo.FileVersion)
    Write-Host ("icon    {0}" -f $(if ($info.VersionInfo.FileDescription) { "embedded" } else { "missing" }))
    Write-Host ""
}

if ($Run) {
    Write-Host "== starting" -ForegroundColor Cyan
    Start-Process $built[0]
}
