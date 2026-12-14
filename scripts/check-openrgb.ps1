# Checks codeberg for a newer OpenRGB release than the one bundled in vendor/openrgb.
# OpenRGB is shipped inside Lumora updates (tested first), never auto-updated on users' PCs.
$root = Split-Path $PSScriptRoot -Parent
$bundled = (Get-Content "$root\vendor\openrgb\VERSION.txt" -ErrorAction SilentlyContinue | Select-Object -First 1)
if (-not $bundled) { $bundled = '1.1' }
$rels = Invoke-RestMethod 'https://codeberg.org/api/v1/repos/OpenRGB/OpenRGB/releases?limit=10' -Headers @{ 'User-Agent' = 'lumora-build' }
$stable = $rels | Where-Object { -not $_.prerelease -and $_.tag_name -match '^release_(\d+(\.\d+)*)$' } | Select-Object -First 1
$latest = $stable.tag_name -replace '^release_', ''
Write-Host "Bundled OpenRGB: $bundled"
Write-Host "Latest stable:   $latest ($($stable.published_at))"
if ([version]($latest + '.0') -gt [version]($bundled + '.0')) {
  Write-Host "NEW VERSION AVAILABLE -> test it, update scripts/fetch-vendor.ps1 and vendor/openrgb, then release Lumora." -ForegroundColor Yellow
  $stable.assets | Where-Object name -match 'Windows_64.*\.zip$' | ForEach-Object { Write-Host "  $($_.browser_download_url)" }
} else {
  Write-Host "Up to date." -ForegroundColor Green
}
