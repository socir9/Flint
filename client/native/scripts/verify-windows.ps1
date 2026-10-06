$ErrorActionPreference='Stop'
& (Join-Path $PSScriptRoot 'native-cargo.ps1') -CommandArguments @('python','scripts/verify.py')
exit $LASTEXITCODE
