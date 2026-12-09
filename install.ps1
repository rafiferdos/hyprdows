# Installs AutoHotkey v2 (if missing) and makes Hyprdows start at login.
$ahk = "$env:LOCALAPPDATA\Programs\AutoHotkey\v2\AutoHotkey64.exe"
if (-not (Test-Path $ahk)) { winget install --id AutoHotkey.AutoHotkey -e --silent }
$ini = Join-Path $PSScriptRoot 'hyprdows.ini'
if (-not (Test-Path $ini)) { Copy-Item (Join-Path $PSScriptRoot 'hyprdows.example.ini') $ini }
$script = Join-Path $PSScriptRoot 'hyprdows.ahk'
$lnk = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\hyprdows.lnk"
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$s.TargetPath = $ahk; $s.Arguments = "`"$script`""; $s.WorkingDirectory = $PSScriptRoot; $s.Save()
Start-Process $ahk -ArgumentList "`"$script`""
Write-Host "Hyprdows running. Press Win+1..9."
