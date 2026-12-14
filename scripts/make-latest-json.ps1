# Builds latest.json for the Tauri updater from the signed NSIS bundle.
# Upload latest.json + the setup .exe to a GitHub release of xNamoRx/lumora.
param([string]$Notes = "")
$root = Split-Path $PSScriptRoot -Parent
$conf = Get-Content "$root\app\tauri.conf.json" -Raw | ConvertFrom-Json
$ver = $conf.version
$exe = "Lumora_${ver}_x64-setup.exe"
$sig = Get-Content "$root\target\release\bundle\nsis\$exe.sig" -Raw
$asset = $exe -replace ' ', '.'   # GitHub replaces spaces in asset names with dots
$json = [ordered]@{
  version  = $ver
  notes    = $Notes
  pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = @{ "windows-x86_64" = @{ signature = $sig.Trim(); url = "https://github.com/xNamoRx/lumora/releases/download/v$ver/$asset" } }
}
# UTF-8 without BOM: the updater's JSON parser rejects a BOM
[IO.File]::WriteAllText("$root\target\release\bundle\nsis\latest.json", ($json | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
Write-Host "latest.json for v$ver -> target\release\bundle\nsis\latest.json"
