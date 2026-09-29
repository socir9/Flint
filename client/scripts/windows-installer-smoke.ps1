param(
  [string]$OutputRoot = '../dist',
  [string]$EvidenceOutput = 'artifacts/package-smoke/windows'
)

$ErrorActionPreference = 'Stop'
$installerDirectory = Join-Path $OutputRoot 'windows'
$installer = Get-ChildItem -LiteralPath $installerDirectory -Filter '*.exe' | Where-Object Length -GT 0 | Select-Object -First 1
if (-not $installer) { throw 'NSIS installer not produced' }
$testBase = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$installRoot = Join-Path $testBase ('OrbitChat-installer-' + [guid]::NewGuid().ToString('N'))
$expectedParent = [IO.Path]::GetFullPath($testBase).TrimEnd([char[]]@([IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar))
$normalizedInstallRoot = [IO.Path]::GetFullPath($installRoot)
if ([IO.Path]::GetDirectoryName($normalizedInstallRoot) -ne $expectedParent -or
    [IO.Path]::GetFileName($normalizedInstallRoot) -notmatch '^OrbitChat-installer-[0-9a-f]{32}$') {
  throw 'Installer smoke path is outside its invocation-owned temporary directory'
}
$uninstaller = $null
$installAttempted = $false
try {
  if (Test-Path -LiteralPath $installRoot) { throw 'Installer smoke path already exists' }
  $installAttempted = $true
  $install = Start-Process -WindowStyle Hidden -FilePath $installer.FullName -ArgumentList @('/S', '/NODESKTOPSHORTCUT', "/D=$installRoot") -Wait -PassThru
  if ($install.ExitCode -ne 0) { throw "NSIS install failed: $($install.ExitCode)" }
  $installDirectory = Get-Item -LiteralPath $installRoot -Force
  if (-not $installDirectory.PSIsContainer -or ($installDirectory.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Installed test directory is not a regular directory'
  }
  $uninstaller = Get-ChildItem -LiteralPath $installRoot -Filter 'Uninstall*.exe' | Select-Object -First 1
  if (-not $uninstaller) { throw 'Uninstaller missing' }
  if ($uninstaller.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Uninstaller must not be a reparse point' }
  $executable = Join-Path $installRoot 'OrbitChat.exe'
  if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw 'Installed executable missing' }
  $marker = Join-Path $installRoot 'resources\orbitchat-package-startup-smoke'
  if (-not (Test-Path -LiteralPath $marker -PathType Leaf)) { throw 'Smoke-only package marker missing' }
  node scripts/package-startup-smoke.mjs $executable $EvidenceOutput
  if ($LASTEXITCODE -ne 0) { throw 'Installed application startup failed' }
} finally {
  if ($installAttempted) {
    $uninstallFailure = $null
    if ($uninstaller) {
      $uninstallerPath = [IO.Path]::GetFullPath($uninstaller.FullName)
      $currentUninstaller = Get-Item -LiteralPath $uninstallerPath -Force -ErrorAction SilentlyContinue
      if (-not $currentUninstaller -or
          $currentUninstaller.PSIsContainer -or
          ($currentUninstaller.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
          [IO.Path]::GetDirectoryName($uninstallerPath) -ne $normalizedInstallRoot) {
        $uninstallFailure = 'Refusing to run a replaced, redirected, or out-of-directory uninstaller'
      } else {
        try {
          $uninstall = Start-Process -WindowStyle Hidden -FilePath $uninstallerPath -ArgumentList '/S' -Wait -PassThru
          if ($uninstall.ExitCode -ne 0) { $uninstallFailure = "NSIS uninstall failed: $($uninstall.ExitCode)" }
          $deadline = [DateTime]::UtcNow.AddSeconds(15)
          while ((Test-Path -LiteralPath (Join-Path $installRoot 'OrbitChat.exe')) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 100 }
          if (Test-Path -LiteralPath (Join-Path $installRoot 'OrbitChat.exe')) { $uninstallFailure = 'Executable remained after uninstall' }
        } catch {
          $uninstallFailure = "NSIS uninstall failed: $($_.Exception.Message)"
        }
      }
    }
    $installDirectory = Get-Item -LiteralPath $installRoot -Force -ErrorAction SilentlyContinue
    if ($installDirectory) {
      $actualRoot = [IO.Path]::GetFullPath($installDirectory.FullName)
      if ([IO.Path]::GetDirectoryName($actualRoot) -ne $expectedParent -or
          [IO.Path]::GetFileName($actualRoot) -notmatch '^OrbitChat-installer-[0-9a-f]{32}$' -or
          ($installDirectory.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Refusing to remove a replaced or redirected installer smoke directory'
      }
      Remove-Item -LiteralPath $actualRoot -Recurse -Force
    }
    if ($uninstallFailure) { throw $uninstallFailure }
  }
}
