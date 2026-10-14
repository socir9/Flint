$ErrorActionPreference='Stop'
$taskOutput=[IO.Path]::GetFullPath('screenshare/artifacts/release-0.2.22')
$taskTool='I:/flint-build-cache/windows/release/orbitchat-release.exe'
$taskProtected=[IO.File]::ReadAllBytes((Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/20261006/metadata-key.dpapi'))
$taskEntropy=[Text.Encoding]::UTF8.GetBytes('OrbitChat private-self-signed update signing key v1')
$taskClear=[Security.Cryptography.ProtectedData]::Unprotect($taskProtected,$taskEntropy,[Security.Cryptography.DataProtectionScope]::CurrentUser)
$taskStart=[Diagnostics.ProcessStartInfo]::new($taskTool)
foreach($taskArg in @('manifest','--config','screenshare/update-core/update-trust.json','--windows',"$taskOutput/OrbitChat-Rust-0.2.22-native-runtime-windows-x86_64.zip",'--arch',"$taskOutput/orbitchat-rust-0.2.22-1-x86_64.pkg.tar.zst",'--version','0.2.22','--minimum','0.1.0','--key-id','orbitchat-private-20261006','--hours','720','--key-source','stdin','--output',"$taskOutput/native-update-manifest.json")){$taskStart.ArgumentList.Add($taskArg)}
$taskStart.UseShellExecute=$false;$taskStart.RedirectStandardInput=$true
$taskChild=[Diagnostics.Process]::Start($taskStart)
$taskChild.StandardInput.Write([Convert]::ToBase64String($taskClear));$taskChild.StandardInput.Close();[Array]::Clear($taskClear,0,$taskClear.Length)
$taskChild.WaitForExit();if($taskChild.ExitCode -ne 0){exit $taskChild.ExitCode}
& $taskTool verify-manifest --config screenshare/update-core/update-trust.json --manifest "$taskOutput/native-update-manifest.json"
exit $LASTEXITCODE
