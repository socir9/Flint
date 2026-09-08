param(
  [ValidateSet("Inspect", "Disable", "Restore")][string]$Action = "Inspect",
  [ValidateSet(0, 1)][int]$Value = 0
)
$ErrorActionPreference = "Stop"
if (-not $IsWindows) { throw "Windows font parameters require Windows" }
if ($Action -ne "Inspect" -and
    ($env:GITHUB_ACTIONS -ne "true" -or $env:RUNNER_ENVIRONMENT -ne "github-hosted")) {
  throw "Font mutation is restricted to disposable GitHub-hosted runners"
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OrbitTestFontParameters {
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW", SetLastError=true)]
  public static extern bool Get(uint action, uint param, out uint value, uint flags);
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW", SetLastError=true)]
  public static extern bool Set(uint action, uint param, IntPtr value, uint flags);
}
'@
[uint32]$before = 0
if (-not [OrbitTestFontParameters]::Get(0x004A, 0, [ref]$before, 0)) {
  throw "Cannot read actual font smoothing through Windows API"
}
if ($Action -ne "Inspect") {
  [uint32]$target = if ($Action -eq "Disable") { 0 } else { $Value }
  # In-memory desktop parameter only: no registry persistence or broadcast flags.
  if (-not [OrbitTestFontParameters]::Set(0x004B, $target, [IntPtr]::Zero, 0)) {
    throw "Cannot configure disposable runner font smoothing"
  }
}
[uint32]$after = 0
if (-not [OrbitTestFontParameters]::Get(0x004A, 0, [ref]$after, 0)) {
  throw "Cannot verify actual font smoothing"
}
if ($Action -ne "Inspect" -and $after -ne $target) {
  throw "Windows did not apply the requested font parameter"
}
@{ action = $Action; before = [int]$before; after = [int]$after; persisted = $false } |
  ConvertTo-Json -Compress
