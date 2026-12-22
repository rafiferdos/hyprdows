# Removes Hyprdows: programs, autostart, Start menu entry. Your settings in %APPDATA%\Hyprdows are kept.
$ErrorActionPreference = 'SilentlyContinue'
$dst = "$env:LOCALAPPDATA\Hyprdows"
Get-Process hyprdows-engine, Hyprdows | Where-Object { $_.Path -like "$dst\*" } | Stop-Process -Force
Start-Sleep -Milliseconds 800
# Hyprland style changed two taskbar options of Windows: put back what was there before
if (Test-Path "$dst\hyprdows-engine.exe") { Start-Process "$dst\hyprdows-engine.exe" '--restore-taskbar' -Wait }
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Hyprdows
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyprdows' -Recurse
Remove-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Hyprdows.lnk"
if (Test-Path "$dst\hyprdows-engine.exe") { Remove-Item $dst -Recurse -Force }
Write-Host "Hyprdows removed. Settings kept in $env:APPDATA\Hyprdows (delete that folder if you don't want them)."
