# Build the Rust launcher using only project-local tools (never installs to C:).
# Usage (from repo root): powershell -ExecutionPolicy Bypass -File tools\build_rust_launcher.ps1 [-Release]
param([switch]$Release)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$env:RUSTUP_HOME = Join-Path $root "tools\rustup"
$env:CARGO_HOME = Join-Path $root "tools\cargo"
$env:CARGO_TARGET_DIR = Join-Path $root "build\rust"
$env:PATH = (Join-Path $root "tools\w64devkit\bin") + ";" + $env:PATH

$rustc = Join-Path $root "tools\rustup\toolchains\1.98.1-x86_64-pc-windows-gnu\bin\rustc.exe"
$cargo = Join-Path $root "tools\rustup\toolchains\1.98.1-x86_64-pc-windows-gnu\bin\cargo.exe"
$gcc = Join-Path $root "tools\w64devkit\bin\gcc.exe"
$env:RUSTC = $rustc
# Compile Windows resource (icon) with windres so the exe shows our logo
# instead of the default blank window icon. Use short paths to handle spaces.
$rc_dir = Join-Path $root "src\launcher_rust"
$windres = Join-Path $root "tools\w64devkit\bin\windres.exe"
$pushd = Get-Location
Set-Location $rc_dir
& $windres -i "app.rc" -o "app.res" -O coff
$rc_exit = $LASTEXITCODE
Set-Location $pushd
if ($rc_exit -ne 0) { exit $rc_exit }
$res_file = Join-Path $rc_dir "app.res"

# Linker is configured in src/launcher_rust/.cargo/config.toml; CARGO_ENCODED_RUSTFLAGS
# (0x1f-separated) adds the project-local libgcc_eh shim and the icon resource.
$sep = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = "-C${sep}link-arg=-L$(Join-Path $root 'tools\rust-link')" + $sep + "-C${sep}link-arg=$res_file"

$manifest = Join-Path $root "src\launcher_rust\Cargo.toml"
$args = @("build", "--manifest-path", $manifest)
if ($Release) { $args += "--release" }
& $cargo @args
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$outDir = if ($Release) { Join-Path $env:CARGO_TARGET_DIR "release" } else { Join-Path $env:CARGO_TARGET_DIR "debug" }
$exe = Join-Path $outDir "GOTCoopStoryLauncher.exe"
$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item $exe (Join-Path $dist "GOTCoopStoryLauncher.exe") -Force
Write-Host "Built: $dist\GOTCoopStoryLauncher.exe"
