$ErrorActionPreference='Stop'
& (Join-Path $PSScriptRoot 'native-cargo.ps1') -CommandArguments @('node','scripts/verify-windows-api.mjs')
exit $LASTEXITCODE
