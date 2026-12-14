# run.ps1 — launcher daemon flh-opencode-proxy (shortcut Desktop / scheduled task).
# Build ulang bila exe hilang/tertinggal, mulai daemon hidden bila belum jalan,
# lalu tulis ringkasan katalog ke Desktop\OpenCode-Proxy-Status.txt.
param(
    [string]$Exe = ""
)
$ErrorActionPreference = "Continue"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:APPDATA\npm;$env:PATH"
$root = $PSScriptRoot
$listen = "127.0.0.1:20130"
$statusFile = Join-Path ([Environment]::GetFolderPath("Desktop")) "OpenCode-Proxy-Status.txt"

function Write-Status([string]$text) {
    $stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $msg = "[$stamp] $text"
    Write-Output $msg
    try { Add-Content -Path $statusFile -Value $msg -Encoding ascii } catch {}
}

if (-not $Exe) {
    $cand = @(
        (Join-Path $root "target\release\flh-opencode-proxy.exe"),
        (Join-Path $root "target\debug\flh-opencode-proxy.exe")
    )
    $Exe = $cand | Where-Object { Test-Path $_ } | Select-Object -First 1
}
$src = Join-Path $root "src\main.rs"
$needsBuild = $false
if (-not $Exe -or -not (Test-Path $Exe)) {
    $needsBuild = $true
} elseif ((Test-Path $src) -and ((Get-Item $src).LastWriteTime -gt (Get-Item $Exe).LastWriteTime)) {
    $needsBuild = $true
}
if ($needsBuild) {
    Write-Status "build flh-opencode-proxy (release)..."
    & cargo build --release --offline --manifest-path (Join-Path $root "Cargo.toml") 2>&1 |
        ForEach-Object { Write-Output $_ }
    if ($LASTEXITCODE -ne 0) {
        Write-Status "BUILD GAGAL exit=$LASTEXITCODE"
        exit 2
    }
    $Exe = Join-Path $root "target\release\flh-opencode-proxy.exe"
}
if (-not (Test-Path $Exe)) {
    Write-Status "exe tidak ditemukan: $Exe"
    exit 2
}

$already = $false
try {
    $h = Invoke-WebRequest -Uri "http://$listen/health" -TimeoutSec 2 -UseBasicParsing
    if ($h.StatusCode -eq 200) { $already = $true }
} catch {}
if ($already) {
    Write-Status "daemon sudah jalan di http://$listen (tidak dimulai ulang)"
} else {
    $proc = Start-Process -FilePath $Exe -WorkingDirectory $root -WindowStyle Hidden -PassThru
    Write-Status "daemon dimulai pid=$($proc.Id) listen=$listen"
}

$ok = $false
for ($i = 0; $i -lt 20; $i++) {
    try {
        $h = Invoke-WebRequest -Uri "http://$listen/health" -TimeoutSec 2 -UseBasicParsing
        if ($h.StatusCode -eq 200) { $ok = $true; break }
    } catch {}
    Start-Sleep -Milliseconds 500
}
if (-not $ok) {
    Write-Status "daemon TIDAK sehat di http://$listen"
    exit 2
}
try {
    $m = Invoke-WebRequest -Uri "http://$listen/v1/models" -TimeoutSec 30 -UseBasicParsing
    $j = $m.Content | ConvertFrom-Json
    $ids = @($j.data | ForEach-Object { $_.id })
    $free = @($ids | Where-Object { $_ -match ':free$|/free$' })
    Write-Status "SEHAT katalog total=$($ids.Count) gratis(:free)=$($free.Count)"
    Write-Status "contoh gratis: $(($free | Select-Object -First 5) -join ', ')"
    Write-Status "endpoint agent: base_url=http://$listen/v1 (OpenAI-compatible, backend opencode run). Stop: taskkill /IM flh-opencode-proxy.exe"
} catch {
    Write-Status "katalog gagal dibaca: $($_.Exception.Message)"
    exit 2
}
exit 0
