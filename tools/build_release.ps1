param(
    [string]$Version = "",
    [switch]$BuildPak,
    [string]$Repak = "",
    [string]$Paks = ""
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$dist = Join-Path $repo "dist"
Set-Location $repo

if (-not $Version) {
    $toml = Get-Content (Join-Path $repo "Cargo.toml") -Raw
    if ($toml -match '(?m)^version\s*=\s*"([^"]+)"') { $Version = $Matches[1] }
}
if (-not $Version) { throw "Cannot determine version" }
Write-Host "Building DualShock Native $Version"

New-Item -ItemType Directory -Force -Path $dist | Out-Null

# 1) Proxy DLL.
cargo build --release --locked -p dualshock-native
if ($LASTEXITCODE -ne 0) { throw "cargo build dualshock-native failed" }
Copy-Item (Join-Path $repo "target\release\XINPUT1_3.dll") (Join-Path $dist "XINPUT1_3.dll") -Force
Copy-Item (Join-Path $repo "DS4Native.ini") (Join-Path $dist "DS4Native.ini") -Force

# 2) Prompt pak (optional rebuild).
$pak = Join-Path $dist "DS4NativePlayStation_p.pak"
if ($BuildPak) {
    if (-not $Repak -or -not $Paks) { throw "-BuildPak requires -Repak and -Paks" }
    python (Join-Path $repo "tools\build_ps_prompt_pak.py") --paks $Paks --repak $Repak --out $pak
    if ($LASTEXITCODE -ne 0) { throw "pak build failed" }
}
if (-not (Test-Path $pak)) {
    throw "Missing $pak - build it first (tools\build_ps_prompt_pak.py) or pass -BuildPak"
}

# 3) Installer (embeds DLL + INI + pak from dist).
$env:DUALSHOCK_REQUIRE_PAYLOAD = "1"
try {
    cargo build --release --locked -p dualshock-native-installer
    if ($LASTEXITCODE -ne 0) { throw "cargo build dualshock-native-installer failed" }
} finally {
    Remove-Item Env:DUALSHOCK_REQUIRE_PAYLOAD -ErrorAction SilentlyContinue
}
Copy-Item (Join-Path $repo "target\release\DualShockNativeSetup.exe") (Join-Path $dist "DualShockNativeSetup.exe") -Force

# 4) Zip + checksums.
$zipName = "GTA-Trilogy-DE-DualShockNative-v$Version-win64.zip"
$stage = Join-Path $dist "GTA-Trilogy-DE-DualShockNative-v$Version-win64"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $stage | Out-Null
$docs = @("README.md", "README_RU.md", "LICENSE", "THIRD_PARTY_NOTICES.md")
$payload = @("DualShockNativeSetup.exe", "XINPUT1_3.dll", "DS4Native.ini", "DS4NativePlayStation_p.pak")
foreach ($f in $payload) { Copy-Item (Join-Path $dist $f) (Join-Path $stage $f) -Force }
foreach ($f in $docs) { Copy-Item (Join-Path $repo $f) (Join-Path $stage $f) -Force }

$zipPath = Join-Path $dist $zipName
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $zipPath, [System.IO.Compression.CompressionLevel]::Optimal, $true)
Remove-Item $stage -Recurse -Force

$sums = @("DualShockNativeSetup.exe", "XINPUT1_3.dll", "DS4NativePlayStation_p.pak", $zipName) | ForEach-Object {
    $h = (Get-FileHash (Join-Path $dist $_) -Algorithm SHA256).Hash.ToLower()
    "$h  $_"
}
$sumsText = ($sums -join "`n") + "`n"
[System.IO.File]::WriteAllText((Join-Path $dist "SHA256SUMS.txt"), $sumsText, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Release artifacts are in $dist"
Get-ChildItem $dist | Select-Object Name, Length | Format-Table -AutoSize
