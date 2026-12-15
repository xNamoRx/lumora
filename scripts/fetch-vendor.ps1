# Downloads third-party binaries bundled by the installer into ./vendor (not stored in git).
$ErrorActionPreference = 'Stop'
# CI networks are flaky: retry downloads a few times before failing the build
$PSDefaultParameterValues['Invoke-WebRequest:MaximumRetryCount'] = 4
$PSDefaultParameterValues['Invoke-WebRequest:RetryIntervalSec'] = 5
$PSDefaultParameterValues['Invoke-RestMethod:MaximumRetryCount'] = 4
$PSDefaultParameterValues['Invoke-RestMethod:RetryIntervalSec'] = 5
$root = Split-Path $PSScriptRoot -Parent
$v = Join-Path $root 'vendor'
New-Item -ItemType Directory -Force "$v\pawnio", "$v\openrgb" | Out-Null
$h = @{ 'User-Agent' = 'lumora-build' }
if ($env:GITHUB_TOKEN) { $h['Authorization'] = "Bearer $env:GITHUB_TOKEN" }   # CI: avoid anonymous API rate limits
$rel = Invoke-RestMethod 'https://api.github.com/repos/namazso/PawnIO.Setup/releases/latest' -Headers $h
$a = $rel.assets | Where-Object name -eq 'PawnIO_setup.exe'
Invoke-WebRequest $a.browser_download_url -OutFile "$v\pawnio\PawnIO_setup.exe" -UseBasicParsing
$zip = Join-Path $env:TEMP 'openrgb.zip'
Invoke-WebRequest 'https://codeberg.org/OpenRGB/OpenRGB/releases/download/release_1.1/OpenRGB_1.1_Windows_64_8e16de2.zip' -OutFile $zip -UseBasicParsing
Expand-Archive $zip "$env:TEMP\openrgb_x" -Force
Copy-Item "$env:TEMP\openrgb_x\OpenRGB Windows 64-bit\*" "$v\openrgb\" -Recurse -Force
Copy-Item (Join-Path $PSScriptRoot 'licenses\gpl-2.0.txt') "$v\openrgb\LICENSE-GPL-2.0.txt"   # kept in the repo: gnu.org times out from CI
"1.1" | Set-Content "$v\openrgb\VERSION.txt"
Write-Host "vendor ready: PawnIO $($rel.tag_name), OpenRGB 1.1"
