$ErrorActionPreference='Stop'
$env:DISABLE_TELEMETRY='1'
$env:SIGNING_CERTIFICATE_THUMBPRINT='2A249F8D5F61A1D1044DFEFF062749295B651F16'
$taskOutput='screenshare/artifacts/release-0.2.22'
$taskTarget='I:/flint-build-cache/windows/release'
python screenshare/scripts/package-runtime.py stage-windows --binary "$taskTarget/screenshare.exe" --helper "$taskTarget/orbitchat-update.exe" --output "$taskOutput/windows-runtime" --runtime-directory C:/ProgramData/chocolatey/lib/ffmpeg/tools/ffmpeg/bin
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
Remove-Item -LiteralPath "$taskOutput/windows-runtime/Flint.exe","$taskOutput/windows-runtime/ScreenShare.exe"
pwsh -NoProfile -File screenshare/scripts/windows-authenticode-sign.ps1 -InputDirectory "$taskOutput/windows-runtime" -PublicTrust screenshare/update-core/update-trust.json -Output "$taskOutput/windows-signing.json"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
Copy-Item -LiteralPath "$taskOutput/windows-runtime/orbitchat.exe" -Destination "$taskOutput/windows-runtime/Flint.exe"
Copy-Item -LiteralPath "$taskOutput/windows-runtime/orbitchat.exe" -Destination "$taskOutput/windows-runtime/ScreenShare.exe"
python screenshare/scripts/package-runtime.py zip-windows --input "$taskOutput/windows-runtime" --output "$taskOutput/OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$taskOutput/windows-runtime/orbitchat.exe" --verify-ui
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$taskOutput/windows-runtime/orbitchat.exe" --verify-media
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$taskTarget/orbitchat-release.exe" verify-windows-file --config screenshare/update-core/update-trust.json --file "$taskOutput/windows-runtime/orbitchat.exe"
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$taskTarget/orbitchat-release.exe" verify-windows-file --config screenshare/update-core/update-trust.json --file "$taskOutput/windows-runtime/orbitchat-update.exe"
exit $LASTEXITCODE
