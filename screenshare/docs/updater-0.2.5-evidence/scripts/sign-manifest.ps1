$ErrorActionPreference='Stop'
$env:DISABLE_TELEMETRY='1'
$out=Join-Path (Get-Location) 'screenshare/artifacts/release-0.2.5'
$tool=Join-Path (Get-Location) '.codex/updater-server-task/target-windows/release/orbitchat-release.exe'
$manifest=Join-Path $out 'native-update-manifest.json'
$arch=Join-Path $out 'orbitchat-rust-0.2.5-1-x86_64.pkg.tar.zst'
$windows=Join-Path $out 'OrbitChat-Rust-0.2.5-native-runtime-windows-x86_64.zip'
$storage=Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/20261006/metadata-key.dpapi'
$protected=[IO.File]::ReadAllBytes($storage)
$entropy=[Text.Encoding]::UTF8.GetBytes('OrbitChat private-self-signed update signing key v1')
$clear=[Security.Cryptography.ProtectedData]::Unprotect($protected,$entropy,[Security.Cryptography.DataProtectionScope]::CurrentUser)
$text=[Convert]::ToBase64String($clear)
$start=[Diagnostics.ProcessStartInfo]::new($tool)
foreach($argument in @('manifest','--config','screenshare/update-core/update-trust.json','--windows',$windows,'--arch',$arch,'--version','0.2.5','--minimum','0.1.0','--key-id','orbitchat-private-20261006','--hours','720','--key-source','stdin','--output',$manifest)){$start.ArgumentList.Add($argument)}
$start.UseShellExecute=$false;$start.RedirectStandardInput=$true
$child=[Diagnostics.Process]::Start($start)
$child.StandardInput.Write($text);$child.StandardInput.Close()
$text=$null;[Array]::Clear($clear,0,$clear.Length)
$child.WaitForExit()
if($child.ExitCode -ne 0){exit $child.ExitCode}
& $tool verify-manifest --config screenshare/update-core/update-trust.json --manifest $manifest
exit $LASTEXITCODE
