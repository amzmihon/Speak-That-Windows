# SpeakThat Windows Installer (Pure-Rust v0.2.1+)
# Usage: irm https://raw.githubusercontent.com/amzmihon/Speak-That-Windows/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'

Write-Host "==========================================" -ForegroundColor Cyan
Write-Host "  SpeakThat + Bionic Reader Installer     " -ForegroundColor White
Write-Host "==========================================" -ForegroundColor Cyan

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$apiUrl = "https://api.github.com/repos/amzmihon/Speak-That-Windows/releases/latest"
$fallbackUrl = "https://github.com/amzmihon/Speak-That-Windows/releases/download/v0.2.1/SpeakThat-Setup-v0.2.1.exe"
$installerPath = Join-Path $env:TEMP "SpeakThat-Setup.exe"

$setupUrl = $null
$assetName = "SpeakThat-Setup-v0.2.1.exe"

try {
    Write-Host ">>> Checking latest release on GitHub..." -ForegroundColor Yellow
    $release = Invoke-RestMethod -Uri $apiUrl -Headers @{ "User-Agent" = "SpeakThat-Installer" } -TimeoutSec 15 -UseBasicParsing
    $asset = $release.assets | Where-Object { $_.name -like "SpeakThat-Setup-*.exe" } | Select-Object -First 1
    if ($null -ne $asset -and $asset.browser_download_url) {
        $setupUrl = $asset.browser_download_url
        $assetName = $asset.name
        Write-Host ">>> Found release asset: $assetName ($($release.tag_name))" -ForegroundColor Cyan
    }
} catch {
    Write-Host ">>> GitHub API lookup unavailable or rate-limited; using v0.2.1 fallback URL." -ForegroundColor DarkYellow
}

if (-not $setupUrl) {
    $setupUrl = $fallbackUrl
}

Write-Host ">>> Downloading $assetName..." -ForegroundColor Yellow

try {
    $request = [System.Net.HttpWebRequest]::Create($setupUrl)
    $request.UserAgent = "SpeakThat-Installer"
    $request.AllowAutoRedirect = $true
    $response = $request.GetResponse()
    try {
        $totalBytes = $response.ContentLength
        $inStream = $response.GetResponseStream()
        $outStream = [System.IO.File]::Create($installerPath)
        try {
            $buffer = New-Object byte[] 65536
            $downloaded = 0L
            $lastPercent = -1
            while (($read = $inStream.Read($buffer, 0, $buffer.Length)) -gt 0) {
                $outStream.Write($buffer, 0, $read)
                $downloaded += $read
                if ($totalBytes -gt 0) {
                    $percent = [int](($downloaded * 100) / $totalBytes)
                    if ($percent -ge ($lastPercent + 10) -or $downloaded -eq $totalBytes) {
                        $dlMb = [math]::Round($downloaded / 1MB, 1)
                        $totMb = [math]::Round($totalBytes / 1MB, 1)
                        Write-Host ("    Progress: {0} / {1} MB ({2}%)" -f $dlMb, $totMb, $percent) -ForegroundColor Gray
                        $lastPercent = $percent
                    }
                }
            }
        } finally {
            $outStream.Dispose()
            $inStream.Dispose()
        }
    } finally {
        $response.Close()
    }
} catch {
    Invoke-WebRequest -Uri $setupUrl -OutFile $installerPath -Headers @{ "User-Agent" = "SpeakThat-Installer" } -UseBasicParsing
}

if (-not (Test-Path $installerPath) -or (Get-Item $installerPath).Length -lt 1000000) {
    throw "Downloaded installer appears invalid or incomplete at $installerPath"
}

Write-Host ">>> Launching SpeakThat Setup Wizard..." -ForegroundColor Green
Start-Process -FilePath $installerPath
Write-Host ">>> Installer launched cleanly." -ForegroundColor Green
