# Builds the installer people download.
#
#   ./scripts/package-installer.ps1
#
# Output: dist-windows/installer/DeskMuse_<version>_x64-setup.exe and SHA256SUMS.txt
# The version is the one in apps/stage/src-tauri/Cargo.toml.
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $root
$app = Join-Path $root "apps/stage/src-tauri"
$made = Join-Path $app "installer/made"

pnpm install --frozen-lockfile
if ($LASTEXITCODE -ne 0) { throw "pnpm install failed" }

# 1. Microsoft's C++ files, which the speech program needs and a new PC may not have.
$runtime = Join-Path $made "speech-runtime"
New-Item -ItemType Directory -Force -Path $runtime | Out-Null
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio/Installer/vswhere.exe"
$studio = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $studio) { throw "Visual Studio's C++ tools were not found" }
foreach ($name in "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcomp140.dll") {
    $file = Get-ChildItem (Join-Path $studio "VC/Redist/MSVC/*/x64/Microsoft.VC*/$name") |
        Sort-Object { $_.VersionInfo.FileVersionRaw } | Select-Object -Last 1
    if (-not $file) { throw "$name was not found in Visual Studio's redistributable files" }
    Copy-Item $file.FullName $runtime
}

# 2. The licences of everything inside.
cargo fetch --locked --manifest-path (Join-Path $app "Cargo.toml")
if ($LASTEXITCODE -ne 0) { throw "cargo fetch failed" }
python scripts/notices.py (Join-Path $made "THIRD-PARTY-NOTICES.txt")
if ($LASTEXITCODE -ne 0) { throw "collecting the licences failed" }

# 3. The program and the installer.
Push-Location (Join-Path $root "apps/stage")
try {
    pnpm tauri build --config src-tauri/tauri.installer.conf.json
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
}
finally {
    Pop-Location
}

$version = (cargo metadata --locked --no-deps --format-version 1 --manifest-path (Join-Path $app "Cargo.toml") | ConvertFrom-Json).packages[0].version
$setup = Join-Path $app "target/release/bundle/nsis/DeskMuse_${version}_x64-setup.exe"
if (-not (Test-Path $setup)) { throw "expected $setup but it was not built" }
$out = Join-Path $root "dist-windows/installer"
New-Item -ItemType Directory -Force -Path $out | Out-Null
Copy-Item $setup $out
$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path $setup -Leaf)" | Set-Content (Join-Path $out "SHA256SUMS.txt") -Encoding ascii
Write-Host "Installer: $out"
