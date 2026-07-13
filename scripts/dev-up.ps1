param([switch]$Build)
if (-not (Test-Path .env)) { throw 'Copy .env.example to .env and set development-only values first.' }
$args = @('compose','up','-d'); if ($Build) { $args += '--build' }; & docker @args
