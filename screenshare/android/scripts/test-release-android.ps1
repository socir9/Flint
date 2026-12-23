#requires -Version 7.2
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'release-android-lib.ps1')
function Assert($Condition,[string]$Message){if(-not $Condition){throw $Message}}
function Reject([scriptblock]$Body){$rejected=$false;try{& $Body|Out-Null}catch{$rejected=$true};Assert $rejected 'Expected rejection'}
$fixture=Join-Path ([IO.Path]::GetTempPath()) ('flint-release-test-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path (Join-Path $fixture 'platform/app') -Force|Out-Null
try {
    [IO.File]::WriteAllText((Join-Path $fixture 'Cargo.toml'),"[package]`nversion = `"0.2.23`"`n")
    [IO.File]::WriteAllText((Join-Path $fixture 'Cargo.lock'),"[[package]]`nname = `"flint-android`"`nversion = `"0.2.23`"`n")
    [IO.File]::WriteAllText((Join-Path $fixture 'platform/app/build.gradle'),"versionName '0.2.23'`nversionCode 20223`n")
    $code=Resolve-VersionCode (Read-AndroidVersion $fixture) '0.2.24'
    Assert ($code -eq 20224) 'Version code must advance once'
    Set-AndroidVersion $fixture '0.2.24' $code
    $current=Read-AndroidVersion $fixture
    Assert ($current.Version -ceq '0.2.24') 'All three version files must agree'
    Assert ((Resolve-VersionCode $current '0.2.24') -eq $code) 'Retry must be idempotent'
    Reject {Resolve-VersionCode $current '0.2.23'}
    Reject {Resolve-VersionCode $current '0.2.25' 20224}
    Reject {Resolve-VersionCode $current '00.2.25'}
    $raw=Join-Path $fixture 'raw.so';$input=Join-Path $fixture 'input.so';$stripped=Join-Path $fixture 'stripped.so'
    [IO.File]::WriteAllText($raw,'native-code-plus-debug-symbols')
    Copy-Item -LiteralPath $raw -Destination $input
    [IO.File]::WriteAllText($stripped,'native-code')
    $apk=Join-Path $fixture 'test.apk'
    $zip=[IO.Compression.ZipFile]::Open($apk,[IO.Compression.ZipArchiveMode]::Create)
    try{[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$stripped,'lib/arm64-v8a/libflint_android.so')|Out-Null}finally{$zip.Dispose()}
    $chain=Test-JniChain $raw $input $stripped $apk
    Assert ($chain.Compiled -cne $chain.Packaged) 'Fixture must exercise Gradle stripping'
    $receipt=@{sourceHash='source-a';apkSha256=(Get-Sha $apk)}
    Assert (Test-ReusableApk $receipt 'source-a' $apk) 'Identical retry must reuse APK'
    Assert (-not (Test-ReusableApk $receipt 'source-b' $apk)) 'Changed sources must invalidate reuse'
    $receipt.apkSha256='wrong'
    Assert (-not (Test-ReusableApk $receipt 'source-a' $apk)) 'Changed artifact must invalidate reuse'
    [IO.File]::WriteAllText($input,'stale-code')
    Reject {Test-JniChain $raw $input $stripped $apk}
    Copy-Item -LiteralPath $raw -Destination $input -Force
    [IO.File]::WriteAllText($stripped,'wrong-packaged-code')
    Reject {Test-JniChain $raw $input $stripped $apk}
    # Both UI variants share the same launcher, signer and package ID.
    function Invoke-ReleaseTool { $script:tree }
    $script:tree='android:name(0x01010003)="dev.flint.FlintActivity"'
    $compose=Join-Path $fixture 'compose.apk'
    Copy-Item -LiteralPath $apk -Destination $compose
    $zip=[IO.Compression.ZipFile]::Open($compose,[IO.Compression.ZipArchiveMode]::Update)
    try{$zip.GetEntry('lib/arm64-v8a/libflint_android.so').Delete();[void]$zip.CreateEntry('classes.dex')}finally{$zip.Dispose()}
    Reject { Assert-ComposeApk $compose 'fake-aapt' }
    $script:tree+=' android:name(0x01010003)="dev.flint.FlintApplication" android:name(0x01010003)="dev.flint.MessageConnectionService"'
    Assert-ComposeApk $compose 'fake-aapt'
    Reject { Assert-ComposeApk $apk 'fake-aapt' }
    Write-Output 'PASS: Compose client required and legacy Slint library rejected'
    Write-Output 'PASS: version migration/retry/downgrade and raw -> JNI -> stripped -> APK verification'
} finally {
    # Only this uniquely owned fixture, never caches or historical artifacts.
    if((Resolve-Path -LiteralPath $fixture).Path -cne $fixture){throw 'Unexpected fixture path'}
    Remove-Item -LiteralPath $fixture -Recurse -Force
}
