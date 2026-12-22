# Installs Hyprdows 2 to %LOCALAPPDATA%\Hyprdows, adds a Start menu shortcut and starts the engine.
# For builds from source, after build.ps1. Everyone else uses Hyprdows-Setup.exe.
$ErrorActionPreference = 'Stop'
if ([Environment]::OSVersion.Version.Build -lt 26100) { throw "Hyprdows needs Windows 11 24H2 (build 26100) or newer; this is build $([Environment]::OSVersion.Version.Build)." }
$src = if (Test-Path "$PSScriptRoot\dist\Hyprdows") { "$PSScriptRoot\dist\Hyprdows" } else { "$PSScriptRoot\Hyprdows" }
if (-not (Test-Path "$src\Hyprdows.exe")) { throw "Build first: .\build.ps1" }
$dst = "$env:LOCALAPPDATA\Hyprdows"
Get-Process hyprdows-engine, Hyprdows -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process AutoHotkey64 -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -match 'hyprdows|windesk' } | Stop-Process -Force
Start-Sleep -Milliseconds 500
New-Item -ItemType Directory -Force $dst | Out-Null
Copy-Item "$src\*" $dst -Recurse -Force
# v1 (AutoHotkey) startup shortcuts would fight the new engine for Win+N
Remove-Item "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\hyprdows.lnk", "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\windesk.lnk" -ErrorAction SilentlyContinue
$ws = New-Object -ComObject WScript.Shell
$s = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Hyprdows.lnk"); $s.TargetPath = "$dst\Hyprdows.exe"; $s.WorkingDirectory = $dst; $s.Save()
# uninstaller + entry in Settings > Apps, unless Hyprdows-Setup.exe made one
if (-not (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyprdows_is1')) {
    Copy-Item "$PSScriptRoot\uninstall.ps1" $dst -Force
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Hyprdows'
    New-Item $key -Force | Out-Null
    $values = @{ DisplayName = 'Hyprdows'; DisplayVersion = (Get-Item "$dst\Hyprdows.exe").VersionInfo.ProductVersion -replace '\+.*'; Publisher = 'rafiferdos'; InstallLocation = $dst
                 DisplayIcon = "$dst\Hyprdows.exe"; UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$dst\uninstall.ps1`"" }
    foreach ($v in $values.GetEnumerator()) { Set-ItemProperty $key -Name $v.Key -Value $v.Value }
}

Start-Process "$dst\hyprdows-engine.exe"   # also registers itself to start with Windows (toggle in the app)
Start-Process "$dst\Hyprdows.exe"
Write-Host "Hyprdows installed to $dst. Press Win+1..9."
