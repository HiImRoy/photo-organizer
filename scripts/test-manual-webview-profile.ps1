[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$launcher = Join-Path $PSScriptRoot "manual-build-start.ps1"
$testRoot = Join-Path (Join-Path $PSScriptRoot "..\test-data") ("profile-check-" + [guid]::NewGuid().ToString("N"))
$dataOne = Join-Path $testRoot (([string][char]0x4e2d) + " data")
$dataTwo = Join-Path $testRoot (([string][char]0x0416) + " data")
$override = Join-Path $testRoot "explicit profile"
$oldData = $env:PHOTO_ORGANIZER_DATA_DIR
$oldProfile = $env:PHOTO_ORGANIZER_WEBVIEW_DATA_DIR

function Assert-ProfilePath([string]$Data, [string]$Profile, [string]$Expected) {
    $env:PHOTO_ORGANIZER_DATA_DIR = $Data
    $env:PHOTO_ORGANIZER_WEBVIEW_DATA_DIR = $Profile
    $output = @(& powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly 2>&1)
    if ($LASTEXITCODE -ne 0) { throw "Launcher check failed: $($output -join [Environment]::NewLine)" }
    $expectedPath = [System.IO.Path]::GetFullPath($Expected)
    $line = ($output | ForEach-Object { "$_" } | Where-Object { $_ -like '*WebView2 profile directory:*' }) -join ""
    if (-not $line.Contains($expectedPath)) { throw "Expected profile $expectedPath, got $line" }
    if (Test-Path -LiteralPath $testRoot) { throw "CheckOnly created the test directory." }
}

try {
    Assert-ProfilePath $dataOne "" (Join-Path $dataOne "webview2-profile")
    Assert-ProfilePath $dataOne "" (Join-Path $dataOne "webview2-profile")
    Assert-ProfilePath $dataTwo "" (Join-Path $dataTwo "webview2-profile")
    Assert-ProfilePath $dataOne $override $override
    Write-Host "WebView2 profile path checks passed."
}
finally {
    $env:PHOTO_ORGANIZER_DATA_DIR = $oldData
    $env:PHOTO_ORGANIZER_WEBVIEW_DATA_DIR = $oldProfile
}
