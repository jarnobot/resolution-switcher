# Builds both executables and the installers.
# Run from the project root: .\build.ps1

$ErrorActionPreference = "Stop"

npm run build
if ($LASTEXITCODE -ne 0) { exit 1 }

Write-Host "`nDone. Outputs:" -ForegroundColor Green
Write-Host "  Installers   : target\release\bundle\  (include both programs)"
Write-Host "  Settings app : target\release\resolution-switcher-app.exe"
Write-Host "  Toggle       : target\release\ResolutionToggle.exe  (pin this to taskbar)"
