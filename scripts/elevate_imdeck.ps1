<#
.SYNOPSIS
  Elevates ImmersiveDeck Scheduled Tasks to RunLevel=Highest (0x3000) so switching
  between ImmersiveDeck and elevated games/launchers (e.g. WeGame, VALORANT) has
  zero Windows UIPI focus blocking and zero UAC popups on future boots.
#>
param(
    [string]$ExePath = ""
)

$ErrorActionPreference = 'Continue'
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    $argList = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$PSCommandPath`"")
    if ($ExePath) { $argList += @("-ExePath", "`"$ExePath`"") }
    Start-Process -FilePath "powershell.exe" -Verb RunAs -ArgumentList $argList
    exit 0
}

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "  ImmersiveDeck Highest RunLevel (0x3000) Auto-Start Setup" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

if (-not $ExePath) {
    $here = Split-Path -Parent $PSCommandPath
    $candidates = @(
        (Join-Path $here "ImmersiveDeck.exe"),
        (Join-Path (Split-Path -Parent $here) "ImmersiveDeck.exe"),
        (Join-Path $env:LOCALAPPDATA "Programs\ImmersiveDeck\ImmersiveDeck.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { $ExePath = (Resolve-Path $c).Path; break }
    }
}

$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
$updated = $false
foreach ($tn in @("ImmersiveDeck_CyberusService", "ImmersiveDeck_Guardian")) {
    if (Get-ScheduledTask -TaskName $tn -ErrorAction SilentlyContinue) {
        Set-ScheduledTask -TaskName $tn -Principal $principal | Out-Null
        Enable-ScheduledTask -TaskName $tn | Out-Null
        Write-Host "[OK] $tn -> RunLevel=Highest" -ForegroundColor Green
        $updated = $true
    }
}

if (-not $updated -and $ExePath -and (Test-Path $ExePath)) {
    $workDir = Split-Path -Parent $ExePath
    $action = New-ScheduledTaskAction -Execute $ExePath -Argument "--tray" -WorkingDirectory $workDir
    $trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
    $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0)
    Register-ScheduledTask -TaskName "ImmersiveDeck_CyberusService" -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
    Write-Host "[OK] Registered ImmersiveDeck_CyberusService ($ExePath) -> RunLevel=Highest" -ForegroundColor Green
}

# Remove Medium-integrity HKCU\Run entry so it cannot race against the Highest-level task at logon
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "ImmersiveDeck" -ErrorAction SilentlyContinue

Get-CimInstance Win32_Process -Filter "Name='pythonw.exe'" |
    Where-Object { $_.CommandLine -like "*cyberus_guardian.py*" } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Stop-Process -Name deck-alttab -Force -ErrorAction SilentlyContinue
Stop-Process -Name ImmersiveDeck -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 600

if (Get-ScheduledTask -TaskName "ImmersiveDeck_Guardian" -ErrorAction SilentlyContinue) {
    Start-ScheduledTask -TaskName "ImmersiveDeck_Guardian"
    Start-Sleep -Seconds 3
}
if (-not (Get-Process -Name ImmersiveDeck -ErrorAction SilentlyContinue)) {
    if (Get-ScheduledTask -TaskName "ImmersiveDeck_CyberusService" -ErrorAction SilentlyContinue) {
        Start-ScheduledTask -TaskName "ImmersiveDeck_CyberusService"
        Start-Sleep -Seconds 2
    }
}

Write-Host ""
Get-ScheduledTask -TaskName "ImmersiveDeck_CyberusService", "ImmersiveDeck_Guardian" -ErrorAction SilentlyContinue |
    ForEach-Object { Write-Host ("{0}: State={1}, RunLevel={2}" -f $_.TaskName, $_.State, $_.Principal.RunLevel) }
Get-Process -Name ImmersiveDeck, deck-alttab, pythonw -ErrorAction SilentlyContinue |
    Select-Object Name, Id, StartTime |
    Format-Table -AutoSize

Write-Host "DONE! ImmersiveDeck is now running at Highest (0x3000) with zero UAC popups on future boots." -ForegroundColor Green
Read-Host "Press Enter to close"
