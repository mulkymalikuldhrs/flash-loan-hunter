# Jalankan daemon flh-model-proxy (dipanggil oleh scheduled task hidden).
param(
    [string]$Exe = "",
    [string]$Config = ""
)
$ErrorActionPreference = "Continue"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$root = $PSScriptRoot
if (-not $Exe) {
    $cand = @(
        (Join-Path $root "target\release\flh-model-proxy.exe"),
        (Join-Path $root "target\debug\flh-model-proxy.exe")
    )
    $Exe = $cand | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Exe) {
    Write-Output "flh-model-proxy.exe tidak ditemukan; build dulu: cargo build --release --manifest-path tools/model-proxy/Cargo.toml"
    exit 2
}
if ($Config) { $env:MODEL_PROXY_CONFIG = $Config }
& $Exe
exit $LASTEXITCODE
