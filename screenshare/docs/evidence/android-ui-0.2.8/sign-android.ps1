$ErrorActionPreference='Stop'
$env:DISABLE_TELEMETRY='1'
$java='C:/Program Files/Android/Android Studio/jbr/bin/java.exe'
$tools='I:/ACLib/.tools/sdk/build-tools/35.0.0'
$out=Join-Path (Get-Location) 'screenshare/artifacts/release-0.2.8'
New-Item -ItemType Directory -Path $out -Force | Out-Null
$unsigned='screenshare/android/platform/app/build/outputs/apk/release/app-release-unsigned.apk'
$aligned=Join-Path $out 'android-aligned-unsigned.apk'
$signed=Join-Path $out 'Flint-0.2.8-arm64.apk'
if(Test-Path $signed){throw 'Historical signed APK already exists'}
& "$tools/zipalign.exe" -P 16 -f 4 $unsigned $aligned
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
$credential=Import-Clixml (Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/android/signer.credential.xml')
$start=[Diagnostics.ProcessStartInfo]::new($java)
foreach($argument in @('-jar',"$tools/lib/apksigner.jar",'sign','--ks',(Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/android/flint-release.jks'),'--ks-pass','stdin','--key-pass','stdin','--out',$signed,$aligned)){$start.ArgumentList.Add($argument)}
$start.UseShellExecute=$false;$start.RedirectStandardInput=$true
$child=[Diagnostics.Process]::Start($start)
$secret=$credential.GetNetworkCredential().Password
$child.StandardInput.WriteLine($secret);$child.StandardInput.WriteLine($secret);$child.StandardInput.Close()
$child.WaitForExit();$secret=$null
if($child.ExitCode -ne 0){exit $child.ExitCode}
& $java -jar "$tools/lib/apksigner.jar" verify --verbose --print-certs $signed
if($LASTEXITCODE -ne 0){exit $LASTEXITCODE}
& "$tools/aapt.exe" dump badging $signed
exit $LASTEXITCODE
