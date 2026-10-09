$ErrorActionPreference = 'Stop'
$testProject = 'orbitchat-suite-' + [Guid]::NewGuid().ToString('N').Substring(0, 12)
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    & docker compose -p $testProject -f compose.test.yaml --profile test run --build --rm backend-test `
        pytest -q -W error --cov=orbitchat --cov-branch --cov-fail-under=90
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & docker compose -p $testProject -f compose.e2e.yaml --profile e2e run --build --rm native-quality
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    # Exact fresh project only; volumes/evidence are retained, no orphan pruning.
    & docker compose -p $testProject -f compose.test.yaml --profile test down
    Pop-Location
}
