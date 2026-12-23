#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Version,
    [ValidateSet('BuildOnly','VerifyOnly','DryRun','Publish')][string]$Mode='BuildOnly',
    [int]$VersionCode=0,
    [string]$Sdk='',
    [string]$JavaHome=$env:JAVA_HOME,
    [string]$Gradle='',
    [string]$TargetDirectory=$env:FLINT_ANDROID_TARGET_DIR,
    [ValidateRange(0,64)][int]$Jobs=0,
    [string]$ArtifactDirectory='',
    [string]$ApkPath='',
    [string]$Server='',
    [switch]$NonInteractive
)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'release-android-lib.ps1')
$policy=Get-Content -LiteralPath (Join-Path $PSScriptRoot 'release-policy.json') -Raw | ConvertFrom-Json
if($env:FLINT_ANDROID_ORIGIN){
    if($Mode -eq 'Publish' -or $env:FLINT_ANDROID_ORIGIN -cne 'https://ghostdrive.zapto.org/native/staging/'){throw 'Staging override is build-only'}
    $policy.origin=$env:FLINT_ANDROID_ORIGIN
}
$android=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repo=[IO.Path]::GetFullPath((Join-Path $android '../..'))
$originalLocation=Get-Location
$lock=$null;$cacheLock=$null;$report=$null;$attempt=$null
$taskClock=[Diagnostics.Stopwatch]::StartNew()
function Save-ReleaseReport {
    $temporary=$reportPath+'.pending'
    [IO.File]::WriteAllText($temporary,($report|ConvertTo-Json -Depth 15),[Text.UTF8Encoding]::new($false))
    [IO.File]::Move($temporary,$reportPath,$true)
}
function Stage([string]$Name,[scriptblock]$Body) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $step=@{name=$Name;status='RUNNING';seconds=0.0}
    $attempt.steps+=,$step
    try { & $Body; $step.status='PASS' }
    catch { $step.status='FAIL';$step.reason=$_.Exception.Message;throw }
    finally { $step.seconds=[math]::Round($clock.Elapsed.TotalSeconds,3);Save-ReleaseReport }
}
function Skip-Stage([string]$Name,[string]$Reason) {
    $attempt.steps+=,@{name=$Name;status='SKIPPED';seconds=0.0;reason=$Reason}
}
try {
    Set-Location -LiteralPath $repo
    $current=Read-AndroidVersion $android
    $code=Resolve-VersionCode $current $Version $VersionCode
    $head=Invoke-ReleaseTool 'git' @('rev-parse','HEAD') -Capture
    $dirty=Invoke-ReleaseTool 'git' @('status','--porcelain','--untracked-files=normal') -Capture
    $branch=Invoke-ReleaseTool 'git' @('branch','--show-current') -Capture
    $common=Invoke-ReleaseTool 'git' @('rev-parse','--path-format=absolute','--git-common-dir') -Capture
    $mainRepo=Split-Path $common -Parent
    if(-not $Sdk){
        foreach($candidate in @($env:ANDROID_SDK_ROOT,$env:ANDROID_HOME,(Join-Path $env:LOCALAPPDATA 'Android/Sdk'),'I:/ACLib/.tools/sdk')|Where-Object {$_}){
            $required=@(('platforms/android-'+$policy.sdkVersion+'/android.jar'),('build-tools/'+$policy.buildToolsVersion+'/zipalign.exe'),('ndk/'+$policy.ndkVersion+'/source.properties'))
            if(@($required|Where-Object {-not (Test-Path -LiteralPath (Join-Path $candidate $_))}).Count -eq 0){$Sdk=$candidate;break}
        }
    }
    if(-not $Sdk){throw 'Pass -Sdk or set ANDROID_SDK_ROOT to the existing SDK'}
    if(-not $JavaHome){$JavaHome=Join-Path $env:ProgramFiles 'Java/jdk-17'}
    if(-not $Gradle){
        $found=@(Get-ChildItem -Path (Join-Path $env:USERPROFILE '.gradle/wrapper/dists/gradle-8.11.1-bin/*/gradle-8.11.1/bin/gradle.bat') -File -ErrorAction SilentlyContinue)
        if($found.Count -ne 1){throw 'Pass -Gradle pointing to the existing Gradle 8.11.1 executable'}
        $Gradle=$found[0].FullName
    }
    if(-not $TargetDirectory){$TargetDirectory=$env:CARGO_TARGET_DIR}
    if(-not $TargetDirectory){
        $legacy=Join-Path (Split-Path $mainRepo -Parent) 'flint-android-build-cache'
        $TargetDirectory=if(Test-Path -LiteralPath $legacy){$legacy}else{Join-Path $mainRepo 'screenshare/android/target'}
    }
    $TargetDirectory=[IO.Path]::GetFullPath($TargetDirectory)
    if(-not $Jobs){
        if($env:CARGO_BUILD_JOBS -match '^[1-9][0-9]?$'){$Jobs=[math]::Min(64,[int]$env:CARGO_BUILD_JOBS)}
        else {
            $Jobs=[math]::Min(8,[Environment]::ProcessorCount)
            $memory=Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
            if($memory){$Jobs=[math]::Max(1,[math]::Min($Jobs,[math]::Floor($memory.FreePhysicalMemory/2MB)))}
        }
    }
    $tools=@{Java=(Join-Path $JavaHome 'bin/java.exe');Gradle=$Gradle;Signer=(Join-Path $Sdk ('build-tools/'+$policy.buildToolsVersion+'/lib/apksigner.jar'));Zipalign=(Join-Path $Sdk ('build-tools/'+$policy.buildToolsVersion+'/zipalign.exe'));Aapt=(Join-Path $Sdk ('build-tools/'+$policy.buildToolsVersion+'/aapt.exe'))}
    foreach($file in $tools.Values){if(-not (Test-Path -LiteralPath $file -PathType Leaf)){throw ('Required existing tool missing: '+$file)}}
    $ndk=Join-Path $Sdk ('ndk/'+$policy.ndkVersion)
    if(-not (Test-Path -LiteralPath (Join-Path $ndk 'toolchains/llvm/prebuilt/windows-x86_64/bin/aarch64-linux-android28-clang.cmd'))){throw 'Configured NDK unavailable'}
    if(-not (Test-Path -LiteralPath (Join-Path $Sdk ('platforms/android-'+$policy.sdkVersion+'/android.jar')))){throw 'Configured Android platform unavailable'}
    $rust=Invoke-ReleaseTool 'rustc' @('-Vv') -Capture
    $targetLib=Invoke-ReleaseTool 'rustc' @('--print','target-libdir','--target','aarch64-linux-android') -Capture
    if(-not (Test-Path -LiteralPath $targetLib)){throw 'Existing Rust aarch64-linux-android target required'}
    if(-not $Server){$Server=$policy.server}
    if($Server -cnotmatch '^[a-zA-Z0-9_.-]+@[a-zA-Z0-9.-]+$'){throw 'Invalid SSH destination'}
    if(-not $ArtifactDirectory){$ArtifactDirectory=Join-Path $android ('artifacts/releases/'+$Version)}
    $ArtifactDirectory=[IO.Path]::GetFullPath($ArtifactDirectory)
    $keyStore=Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/android/flint-release.jks'
    $credential=Join-Path $env:LOCALAPPDATA 'OrbitChat/PrivateRelease/android/signer.credential.xml'
    $plan=[ordered]@{mode=$Mode;version=$Version;versionCode=$code;repo=$repo;branch=$branch;repoClean=([string]::IsNullOrWhiteSpace($dirty));targetDirectory=$TargetDirectory;cacheExists=(Test-Path -LiteralPath $TargetDirectory);sdk=$Sdk;gradle=$Gradle;rustJobs=$Jobs;artifacts=$ArtifactDirectory;signingAvailable=((Test-Path -LiteralPath $keyStore)-and(Test-Path -LiteralPath $credential));publication=($Mode -eq 'Publish');server=$Server}
    if($Mode -eq 'DryRun') {
        # No files, version edits, keys, SSH uploads, locks or daemons in DryRun.
        $plan['seconds']=[math]::Round($taskClock.Elapsed.TotalSeconds,3)
        $plan['warning']=if($dirty){'Build/Publish would reject unrelated local changes; they are preserved'}else{''}
        $plan|ConvertTo-Json -Depth 5
        return
    }
    if($ApkPath -and $Mode -ne 'VerifyOnly'){throw '-ApkPath is only for standalone VerifyOnly'}
    foreach($generated in @($ArtifactDirectory,$TargetDirectory)){
        if($generated.StartsWith($repo+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){
            & git check-ignore -q -- $generated
            if($LASTEXITCODE -ne 0){throw 'Generated artifacts/cache inside the checkout must be gitignored'}
        }
    }
    New-Item -ItemType Directory -Path $ArtifactDirectory -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $android 'artifacts') -Force | Out-Null
    $lock=[IO.File]::Open((Join-Path $android 'artifacts/.release.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
    $reportPath=Join-Path $ArtifactDirectory 'report.json'
    if(Test-Path -LiteralPath $reportPath){$report=Get-Content -LiteralPath $reportPath -Raw|ConvertFrom-Json -AsHashtable}
    else{$report=@{schema=1;version=$Version;versionCode=$code;attempts=@();sourceCommit=$head}}
    if($report.version -cne $Version -or $report.versionCode -ne $code){throw 'Existing report belongs to a different release'}
    $attempt=@{mode=$Mode;started=[DateTime]::UtcNow.ToString('o');status='RUNNING';steps=@(@{name='preflight';status='PASS';seconds=[math]::Round($taskClock.Elapsed.TotalSeconds,3)})}
    $report.attempts+=,$attempt;$report['plan']=$plan
    if($Mode -ne 'VerifyOnly') {
        New-Item -ItemType Directory -Path $TargetDirectory -Force | Out-Null
        $cacheLock=[IO.File]::Open((Join-Path $TargetDirectory '.flint-release.lock'),[IO.FileMode]::OpenOrCreate,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
        if($branch -eq 'main'){throw 'Do not release from main'}
        & git merge-base --is-ancestor origin/integration HEAD
        if($LASTEXITCODE -ne 0){throw 'Checkout must include the current fetched origin/integration'}
        if($dirty) {
            $diff=Invoke-ReleaseTool 'git' @('diff','--binary') -Capture
            $hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($dirty+"`n"+$diff))).ToLowerInvariant()
            if(-not $report.ContainsKey('ownedDiff') -or $report.ownedDiff -cne $hash -or $report.sourceCommit -cne $head){throw 'Unrelated/changed dirty files rejected; commit or preserve them separately'}
        }
        Stage 'version' {
            Set-AndroidVersion $android $Version $code
            $d=Invoke-ReleaseTool 'git' @('status','--porcelain','--untracked-files=normal') -Capture
            $patch=Invoke-ReleaseTool 'git' @('diff','--binary') -Capture
            $report['ownedDiff']=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($d+"`n"+$patch))).ToLowerInvariant()
        }
    }
    $identity=[ordered]@{rust=$rust;ndk=(Get-Sha (Join-Path $ndk 'source.properties'));sdk=(Get-Sha (Join-Path $Sdk 'platforms/android-35/source.properties'));java=$tools.Java;rustflags=$env:RUSTFLAGS;encodedRustflags=$env:CARGO_ENCODED_RUSTFLAGS;recipe=(Get-Sha (Join-Path $PSScriptRoot 'build-native.ps1'))}
    $fingerprint=Get-ReleaseSourceHash $repo $identity
    $apk=if($ApkPath){[IO.Path]::GetFullPath($ApkPath)}else{Join-Path $ArtifactDirectory ('Flint-'+$Version+'-arm64.apk')}
    $reused=Test-ReusableApk $report $fingerprint $apk
    if($Mode -ne 'VerifyOnly' -and -not $reused) {
        if(Test-Path -LiteralPath $apk){throw 'Existing APK preserved; use VerifyOnly or a new artifact directory'}
        $report['sourceHash']=$fingerprint
        $env:DISABLE_TELEMETRY='1';$env:JAVA_HOME=$JavaHome;$env:ANDROID_HOME=$Sdk;$env:ANDROID_SDK_ROOT=$Sdk
        Stage 'rust' { & (Join-Path $PSScriptRoot 'build-native.ps1') -Sdk $Sdk -NdkVersion $policy.ndkVersion -TargetDirectory $TargetDirectory -Jobs $Jobs; if($LASTEXITCODE -ne 0){throw 'Native build failed'} }
        Stage 'gradle' { Invoke-ReleaseTool $tools.Gradle @('-p',(Join-Path $android 'platform'),'assembleRelease','--offline','--daemon','--build-cache') }
        if((Get-ReleaseSourceHash $repo $identity) -cne $fingerprint){throw 'Release inputs changed during build; no signing/publication'}
        Stage 'sign' {
            $aligned=Join-Path $ArtifactDirectory 'aligned-unsigned.apk'
            if(Test-Path -LiteralPath $aligned){throw 'Previous aligned input preserved; choose a new artifact directory'}
            Invoke-ReleaseTool $tools.Zipalign @('-P','16','4',(Join-Path $android 'platform/app/build/outputs/apk/release/app-release-unsigned.apk'),$aligned)
            Sign-AndroidApk $tools.Java $tools.Signer $keyStore $credential $aligned $apk
        }
    } else {foreach($name in @('rust','gradle','sign')){Skip-Stage $name 'Verified artifact reuse / VerifyOnly; no rebuild or resign'}}
    Stage 'verify' {
        $script:manifest=Test-AndroidApk $apk $Version $code $tools $policy
        if($Mode -ne 'VerifyOnly' -and -not $reused) {
            $stripped=@(Get-ChildItem -LiteralPath (Join-Path $android 'platform/app/build/intermediates/stripped_native_libs/release') -Filter libflint_android.so -Recurse -File)
            if($stripped.Count -ne 1){throw 'Expected exactly one Gradle-produced JNI library'}
            $report['jni']=Test-JniChain (Join-Path $TargetDirectory 'aarch64-linux-android/release/libflint_android.so') (Join-Path $android 'platform/app/src/main/jniLibs/arm64-v8a/libflint_android.so') $stripped[0].FullName $apk
        } elseif($reused -and $report.ContainsKey('jni')) {
            if((Get-ApkNativeHash $apk) -cne $report.jni.Packaged -or $report.jni.Input -cne $report.jni.Compiled -or $report.jni.Packaged -cne $report.jni.Transformed){throw 'Recorded JNI chain does not match APK'}
        } else {$report['jniLimit']='Standalone APK verified; no producer JNI chain available'}
        $report['apkSha256']=$manifest.sha256
        $manifestPath=Join-Path $ArtifactDirectory 'mobile-update-manifest.json'
        if(Test-Path -LiteralPath $manifestPath){
            $existing=Get-Content -LiteralPath $manifestPath -Raw|ConvertFrom-Json -AsHashtable
            if($existing.Count -ne $manifest.Count){throw 'Existing metadata differs; preserve it'}
            foreach($field in $manifest.Keys){if(-not $existing.ContainsKey($field) -or [string]$existing[$field] -cne [string]$manifest[$field]){throw 'Existing metadata differs; preserve it'}}
        } else {[IO.File]::WriteAllText($manifestPath,($manifest|ConvertTo-Json),[Text.UTF8Encoding]::new($false))}
    }
    if($Mode -eq 'Publish') {
        Stage 'publish' {
            $remote='/home/'+($Server.Split('@')[0])+'/.cache/flint-android-release/'+$Version+'-'+[guid]::NewGuid().ToString('N')
            Invoke-ReleaseTool 'ssh' @('-o','BatchMode=yes',$Server,('mkdir -p -m 700 '+$remote+'/bundle'))
            Invoke-ReleaseTool 'scp' @('-q',$apk,(Join-Path $ArtifactDirectory 'mobile-update-manifest.json'),($Server+':'+$remote+'/bundle/'))
            Invoke-ReleaseTool 'scp' @('-q',(Join-Path $PSScriptRoot 'publish-android.py'),(Join-Path $PSScriptRoot 'release-policy.json'),($Server+':'+$remote+'/'))
            $sudo=if($NonInteractive){'sudo -n'}else{'sudo'}
            $tty=if($NonInteractive){'-T'}else{'-t'}
            # Exactly one explicit mutation gate. SSH/sudo auth is never stored here.
            $candidateHash=Get-Sha (Join-Path $ArtifactDirectory 'mobile-update-manifest.json')
            Invoke-ReleaseTool 'ssh' @($tty,'-o','BatchMode=yes',$Server,($sudo+' python3 '+$remote+'/publish-android.py --mode Publish --bundle '+$remote+'/bundle --candidate-sha256 '+$candidateHash+' --release-sha '+$head))
        }
        Stage 'https' {
            foreach($uri in @($policy.origin+'android/mobile-update-manifest.json',$policy.origin+'android/releases/'+$Version+'/mobile-update-manifest.json',$manifest.url)) {
                $actual=Get-HttpsDigest $uri
                $expected=if($uri.EndsWith('.apk')){@{sha256=$manifest.sha256;bytes=$manifest.bytes}}else{@{sha256=(Get-Sha (Join-Path $ArtifactDirectory 'mobile-update-manifest.json'));bytes=(Get-Item -LiteralPath (Join-Path $ArtifactDirectory 'mobile-update-manifest.json')).Length}}
                if($actual.sha256 -cne $expected.sha256 -or $actual.bytes -ne $expected.bytes){throw 'HTTPS readback differs from verified local release'}
            }
        }
    } else {Skip-Stage 'publish' 'Explicit Publish required; production untouched';Skip-Stage 'https' 'No production publication requested'}
    $attempt.status='PASS'
} catch {
    if($attempt){$attempt.status='FAIL';$attempt['reason']=$_.Exception.Message}
    throw
} finally {
    if($attempt){$attempt['seconds']=[math]::Round($taskClock.Elapsed.TotalSeconds,3);$attempt['finished']=[DateTime]::UtcNow.ToString('o');Save-ReleaseReport}
    if($lock){$lock.Dispose()}
    if($cacheLock){$cacheLock.Dispose()}
    Set-Location $originalLocation
}
if($report){Write-Output ($report.attempts[-1]|ConvertTo-Json -Depth 6);Write-Output ('Report: '+$reportPath)}
