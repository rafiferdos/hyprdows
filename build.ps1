# Builds the Rust engine + WinUI 3 app into .\dist\Hyprdows (self-contained, no runtime install needed).
$ErrorActionPreference = 'Continue'   # cargo writes warnings to stderr; failures are caught via exit codes
$root = $PSScriptRoot
Push-Location "$root\engine"; cargo build --release; if ($LASTEXITCODE) { throw 'engine build failed' }; Pop-Location
# nothing of an earlier build may stay behind
if (Test-Path "$root\dist\Hyprdows") { Remove-Item "$root\dist\Hyprdows" -Recurse -Force }
Push-Location "$root\app"; dotnet publish -c Release -r win-x64 --self-contained -p:Platform=x64 -o "$root\dist\Hyprdows"; if ($LASTEXITCODE) { throw 'app build failed' }; Pop-Location
Copy-Item "$root\engine\target\release\hyprdows-engine.exe" "$root\dist\Hyprdows\" -Force
Write-Host "Built: $root\dist\Hyprdows"
