$ErrorActionPreference='Stop'
$taskSdk='I:/ACLib/.tools/sdk'
$taskPrivate=Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/android'
$taskOutput='screenshare/artifacts/release-0.2.22'
New-Item -ItemType Directory -Path $taskOutput -Force | Out-Null
$taskCredential=Import-Clixml (Join-Path $taskPrivate 'signer.credential.xml')
$taskPassword=$taskCredential.GetNetworkCredential().Password
$taskUnsigned='screenshare/android/platform/app/build/outputs/apk/release/app-release-unsigned.apk'
$taskAligned=Join-Path $taskOutput 'android-aligned-unsigned.apk'
$taskSigned=Join-Path $taskOutput 'Flint-0.2.22-arm64.apk'
& "$taskSdk/build-tools/35.0.0/zipalign.exe" -P 16 -f 4 $taskUnsigned $taskAligned
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
$taskCommand=[Diagnostics.ProcessStartInfo]::new('C:/Program Files/Java/jdk-17/bin/java.exe')
foreach($taskArg in @('-jar',"$taskSdk/build-tools/35.0.0/lib/apksigner.jar",'sign','--ks',(Join-Path $taskPrivate 'flint-release.jks'),'--ks-key-alias',$taskCredential.UserName,'--ks-pass','stdin','--key-pass','stdin','--out',$taskSigned,$taskAligned)){$taskCommand.ArgumentList.Add($taskArg)}
$taskCommand.UseShellExecute=$false;$taskCommand.RedirectStandardInput=$true
$taskChild=[Diagnostics.Process]::Start($taskCommand)
$taskChild.StandardInput.WriteLine($taskPassword);$taskChild.StandardInput.WriteLine($taskPassword);$taskChild.StandardInput.Close();$taskPassword=$null
$taskChild.WaitForExit();if($taskChild.ExitCode -ne 0){exit $taskChild.ExitCode}
& 'C:/Program Files/Java/jdk-17/bin/java.exe' -jar "$taskSdk/build-tools/35.0.0/lib/apksigner.jar" verify --verbose --print-certs $taskSigned
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$taskSdk/build-tools/35.0.0/aapt.exe" dump badging $taskSigned
exit $LASTEXITCODE
