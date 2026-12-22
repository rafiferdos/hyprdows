# Builds dist\Hyprdows-Setup.exe from dist\Hyprdows (run build.ps1 first). Needs Inno Setup 6: winget install JRSoftware.InnoSetup
$ErrorActionPreference = 'Stop'
$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is missing: winget install JRSoftware.InnoSetup' }
& $iscc /Qp "$PSScriptRoot\hyprdows.iss"; if ($LASTEXITCODE) { throw 'setup build failed' }
$f = Get-Item "$PSScriptRoot\..\dist\Hyprdows-Setup.exe"; Write-Host ("Built: {0}, {1:N0} MB" -f $f.FullName, ($f.Length / 1MB))
