# run.ps1 — launcher daemon flh-model-proxy (dipakai shortcut Desktop,
# scheduled task install-startup.ps1, dan manual).
# Perilaku: build ulang bila exe hilang/lebih lama dari source, suntik API key
# 9Router dari config OpenCode secara senyap (tidak pernah dicetak), mulai
# daemon tersembunyi bila belum jalan, cek /health + katalog model (termasuk
# hitungan model gratis), lalu tulis ringkasan ke Desktop\FLH-Model-Proxy-Status.txt.
param(
    [string]$Exe = "",
    [string]$Config = ""
)
$ErrorActionPreference = "Continue"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$root = $PSScriptRoot
$statusFile = Join-Path ([Environment]::GetFolderPath("Desktop")) "FLH-Model-Proxy-Status.txt"

function Write-Status([string]$text) {
    $stamp = Get-Date -Format "yyyy-MM-dd HH:mm:ss"
    $msg = "[$stamp] $text"
    Write-Output $msg
    try { Add-Content -Path $statusFile -Value $msg -Encoding ascii } catch {}
}

# 1) Resolve exe (release didahulukan) + auto-build bila hilang/tertinggal.
if (-not $Exe) {
    $cand = @(
        (Join-Path $root "target\release\flh-model-proxy.exe"),
        (Join-Path $root "target\debug\flh-model-proxy.exe")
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
    Write-Status "build flh-model-proxy (release)..."
    & cargo build --release --offline --manifest-path (Join-Path $root "Cargo.toml") 2>&1 |
        ForEach-Object { Write-Output $_ }
    if ($LASTEXITCODE -ne 0) {
        Write-Status "BUILD GAGAL exit=$LASTEXITCODE (lihat output di atas)"
        exit 2
    }
    $Exe = Join-Path $root "target\release\flh-model-proxy.exe"
}
if (-not (Test-Path $Exe)) {
    Write-Status "exe tidak ditemukan: $Exe"
    exit 2
}

# 2) Suntik key 9Router dari config OpenCode secara senyap (nilai tidak dicetak).
if (-not $env:NINE_ROUTER_API_KEY) {
    try {
        $ocPath = Join-Path $env:USERPROFILE ".config\opencode\opencode.json"
        $oc = Get-Content $ocPath -Raw | ConvertFrom-Json
        $k = $oc.provider.'9router'.options.apiKey
        if ($k) { $env:NINE_ROUTER_API_KEY = [string]$k }
    } catch {}
}
if ($Config) {
    $env:MODEL_PROXY_CONFIG = $Config
} elseif (-not $env:MODEL_PROXY_CONFIG) {
    $example = Join-Path $root "model-proxy.example.json"
    if (Test-Path $example) { $env:MODEL_PROXY_CONFIG = $example }
}

# 3) Mulai daemon bila belum ada yang mendengarkan di 20129.
$listen = "127.0.0.1:20129"
$already = $false
try {
    $h = Invoke-WebRequest -Uri "http://$listen/health" -TimeoutSec 2 -UseBasicParsing
    if ($h.StatusCode -eq 200) { $already = $true }
} catch {}
$proc = $null
if ($already) {
    Write-Status "daemon sudah jalan di http://$listen (tidak dimulai ulang)"
} else {
    $proc = Start-Process -FilePath $Exe -WorkingDirectory $root -WindowStyle Hidden -PassThru
    Write-Status "daemon dimulai pid=$($proc.Id) listen=$listen"
}

# 4) Tunggu sehat lalu segarkan katalog (auto-probe upstream) dan hitung yang gratis.
$ok = $false
for ($i = 0; $i -lt 20; $i++) {
    try {
        $h = Invoke-WebRequest -Uri "http://$listen/health" -TimeoutSec 2 -UseBasicParsing
        if ($h.StatusCode -eq 200) { $ok = $true; break }
    } catch {}
    Start-Sleep -Milliseconds 500
}
if (-not $ok) {
    Write-Status "daemon TIDAK sehat di http://$listen (cek portterpakai / jalankan manual di terminal)"
    exit 2
}
try {
    $m = Invoke-WebRequest -Uri "http://$listen/v1/models" -TimeoutSec 30 -UseBasicParsing
    $j = $m.Content | ConvertFrom-Json
    $ids = @($j.data | ForEach-Object { $_.id })
    $free = @($ids | Where-Object { $_ -match ':free$|/free$|free$' })
    Write-Status "SEHAT upstream katalog total=$($ids.Count) gratis=$($free.Count)"
    Write-Status "contoh gratis: $(($free | Select-Object -First 5) -join ', ')"
    Write-Status "endpoint agent: base_url=http://$listen/v1 (OpenAI-compatible). Stop: taskkill /IM flh-model-proxy.exe"
} catch {
    Write-Status "katalog gagal dibaca: $($_.Exception.Message)"
    exit 2
}
exit 0
