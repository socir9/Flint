$ErrorActionPreference = 'Stop'
$installer = Get-ChildItem ../dist/windows -Filter '*.exe' | Where-Object Length -GT 0 | Select-Object -First 1
if (-not $installer) { throw 'NSIS installer not produced' }
$testBase = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$installRoot = Join-Path $testBase ('OrbitChat-installer-' + [guid]::NewGuid().ToString('N'))
$uninstaller = $null
try {
  $install = Start-Process -WindowStyle Hidden -FilePath $installer.FullName -ArgumentList @('/S', '/NODESKTOPSHORTCUT', "/D=$installRoot") -Wait -PassThru
  if ($install.ExitCode -ne 0) { throw "NSIS install failed: $($install.ExitCode)" }
  $executable = Join-Path $installRoot 'OrbitChat.exe'
  if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw 'Installed executable missing' }
  $uninstaller = Get-ChildItem -LiteralPath $installRoot -Filter 'Uninstall*.exe' | Select-Object -First 1
  if (-not $uninstaller) { throw 'Uninstaller missing' }
  node scripts/package-startup-smoke.mjs $executable artifacts/package-smoke/windows
  if ($LASTEXITCODE -ne 0) { throw 'Installed application startup failed' }
} finally {
  if ($uninstaller) {
    $uninstall = Start-Process -WindowStyle Hidden -FilePath $uninstaller.FullName -ArgumentList '/S' -Wait -PassThru
    if ($uninstall.ExitCode -ne 0) { throw "NSIS uninstall failed: $($uninstall.ExitCode)" }
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    while ((Test-Path -LiteralPath (Join-Path $installRoot 'OrbitChat.exe')) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100 }
    if (Test-Path -LiteralPath (Join-Path $installRoot 'OrbitChat.exe')) { throw 'Executable remained after uninstall' }
  }
}
