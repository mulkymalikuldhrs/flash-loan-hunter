# install-startup.ps1 — daftarkan flh-model-proxy sebagai Scheduled Task
# ONLOGON tersembunyi (Windows). Aman dites dengan -WhatIf; registrasi hanya
# terjadi bila dijalankan tanpa -WhatIf (meminta persetujuan ShouldProcess).
# Lepas: .\install-startup.ps1 -Uninstall
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [switch]$Uninstall,
    [string]$TaskName = "FLH Model Proxy",
    [string]$Exe = ""
)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$runPs1 = Join-Path $root "run.ps1"
if (-not (Test-Path $runPs1)) { throw "run.ps1 tidak ditemukan di $root" }

if ($Uninstall) {
    if ($PSCmdlet.ShouldProcess($TaskName, "Unregister scheduled task")) {
        Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
        Write-Output "Terlepas: $TaskName"
    }
    return
}

$action = New-ScheduledTaskAction -Execute "powershell.exe" `
    -Argument "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$runPs1`"" `
    -WorkingDirectory $root
$trigger = New-ScheduledTaskTrigger -AtLogOn
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit 0 -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Limited
if ($PSCmdlet.ShouldProcess($TaskName, "Register ONLOGON hidden scheduled task")) {
    Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger `
        -Settings $settings -Principal $principal -Description "flh-model-proxy daemon (loopback, paper/local)" -Force | Out-Null
    Write-Output "Terdaftar: $TaskName (ONLOGON, hidden). Mulai sekarang: Start-ScheduledTask -TaskName '$TaskName'"
}
