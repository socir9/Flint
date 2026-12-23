param(
    [Parameter(Mandatory)][string]$AuthorityTool,
    [Parameter(Mandatory)][string]$WindowsPackage,
    [Parameter(Mandatory)][string]$ArchPackage,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [string]$Config = 'screenshare/update-core/update-trust.json',
    [string]$KeyPath = (Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/20261006/metadata-key.dpapi'),
    [int]$Hours = 168
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$authority = (Resolve-Path -LiteralPath $AuthorityTool).Path
$configPath = (Resolve-Path -LiteralPath $Config).Path
$windowsPath = (Resolve-Path -LiteralPath $WindowsPackage).Path
$archPath = (Resolve-Path -LiteralPath $ArchPackage).Path
$keyFile = (Resolve-Path -LiteralPath $KeyPath).Path
$out = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $out -Force | Out-Null
$manifest = Join-Path $out 'native-update-manifest.json'
if (Test-Path -LiteralPath $manifest) { throw 'Manifest output already exists' }
if ($Version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { throw 'Invalid release version' }
if ($Hours -lt 1 -or $Hours -gt 720) { throw 'Manifest validity is outside the approved bound' }

# The entropy and DPAPI scope are part of the existing private release trust
# chain.  The clear key is streamed to the authority and wiped immediately.
$protected = [IO.File]::ReadAllBytes($keyFile)
$entropy = [Text.Encoding]::UTF8.GetBytes('OrbitChat private-self-signed update signing key v1')
$clear = $null
$encoded = $null
try {
    $clear = [Security.Cryptography.ProtectedData]::Unprotect(
        $protected, $entropy, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    $encoded = [Convert]::ToBase64String($clear)
    $start = [Diagnostics.ProcessStartInfo]::new($authority)
    foreach ($argument in @(
        'manifest', '--config', $configPath, '--windows', $windowsPath, '--arch', $archPath,
        '--version', $Version, '--minimum', '0.1.0', '--key-id', 'orbitchat-private-20261006',
        '--hours', "$Hours", '--key-source', 'stdin', '--output', $manifest
    )) { $start.ArgumentList.Add($argument) }
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $child = [Diagnostics.Process]::Start($start)
    $child.StandardInput.Write($encoded)
    $child.StandardInput.Close()
    $child.WaitForExit()
    if ($child.ExitCode -ne 0) { throw "Release authority failed with exit code $($child.ExitCode)" }
    & $authority verify-manifest --config $configPath --manifest $manifest
    if ($LASTEXITCODE -ne 0) { throw 'Signed manifest verification failed' }
    Get-FileHash -LiteralPath $manifest -Algorithm SHA256 | ConvertTo-Json -Compress | Set-Content -LiteralPath (Join-Path $out 'manifest-sha256.json') -Encoding utf8
}
finally {
    $encoded = $null
    if ($clear) { [Array]::Clear($clear, 0, $clear.Length) }
    if ($protected) { [Array]::Clear($protected, 0, $protected.Length) }
    if ($entropy) { [Array]::Clear($entropy, 0, $entropy.Length) }
}
