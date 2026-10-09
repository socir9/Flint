param([string]$Project, [switch]$DeleteTestData)
$ErrorActionPreference = 'Stop'
if ($Project -notmatch '^orbitchat-suite-[a-z0-9-]+$') {
    throw 'Specify the exact owned orbitchat-suite-* project; unrelated stacks are refused'
}
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $cleanupArguments = @('compose', '-p', $Project, '-f', 'compose.test.yaml', '--profile', 'test', 'down')
    # Only this explicit test database/object store; native caches/evidence are excluded.
    if ($DeleteTestData) { $cleanupArguments += '--volumes' }
    & docker @cleanupArguments
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
