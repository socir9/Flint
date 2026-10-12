$ErrorActionPreference='Stop'
$env:DISABLE_TELEMETRY='1'
$env:CARGO_TARGET_DIR=Join-Path (Get-Location) '.codex/updater-server-task/target-windows'
$env:SIGNING_CERTIFICATE_THUMBPRINT='2A249F8D5F61A1D1044DFEFF062749295B651F16'
$out='screenshare/artifacts/release-0.2.5'
& C:/Python312/python.exe screenshare/scripts/package-runtime.py stage-windows --binary "$env:CARGO_TARGET_DIR/release/screenshare.exe" --helper "$env:CARGO_TARGET_DIR/release/orbitchat-update.exe" --output "$out/windows-runtime-final" --runtime-directory C:/ProgramData/chocolatey/lib/ffmpeg/tools/ffmpeg/bin
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
# The stage intentionally creates aliases as hardlinks. Detach those two owned
# names before signing, then copy the exact signed bytes into regular files.
Remove-Item -LiteralPath "$out/windows-runtime-final/Flint.exe","$out/windows-runtime-final/ScreenShare.exe"
& pwsh -NoProfile -File screenshare/scripts/windows-authenticode-sign.ps1 -InputDirectory "$out/windows-runtime-final" -PublicTrust screenshare/update-core/update-trust.json -Output "$out/windows-signing-final.json"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
Copy-Item -LiteralPath "$out/windows-runtime-final/orbitchat.exe" -Destination "$out/windows-runtime-final/Flint.exe"
Copy-Item -LiteralPath "$out/windows-runtime-final/orbitchat.exe" -Destination "$out/windows-runtime-final/ScreenShare.exe"
& C:/Python312/python.exe screenshare/scripts/package-runtime.py zip-windows --input "$out/windows-runtime-final" --output "$out/OrbitChat-Rust-0.2.5-native-runtime-windows-x86_64.zip"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$out/windows-runtime-final/orbitchat.exe" --verify-ui
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$out/windows-runtime-final/orbitchat.exe" --verify-media
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$env:CARGO_TARGET_DIR/release/orbitchat-release.exe" verify-windows-file --config screenshare/update-core/update-trust.json --file "$out/windows-runtime-final/orbitchat.exe"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$env:CARGO_TARGET_DIR/release/orbitchat-release.exe" verify-windows-file --config screenshare/update-core/update-trust.json --file "$out/windows-runtime-final/orbitchat-update.exe"
exit $LASTEXITCODE
