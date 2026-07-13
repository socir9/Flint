$ErrorActionPreference = 'Stop'
$commands = 'git','docker','node','npm','python'
foreach ($command in $commands) { if (-not (Get-Command $command -ErrorAction SilentlyContinue)) { throw "Missing required command: $command" }; & $command --version }
docker compose version
docker info --format '{{.ServerVersion}}'
git status --short --branch
git worktree list
Get-PSDrive -PSProvider FileSystem | Select-Object Name,Free,Root
if (Test-Path .env) { Write-Output '.env found (not printed)' } else { Write-Warning 'No .env; copy .env.example before starting services.' }
docker compose --env-file .env.example config --quiet
Write-Output 'Doctor completed without modifying the system.'
