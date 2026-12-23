Set-StrictMode -Version Latest

function Get-Sha([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Read-AndroidVersion([string]$Root) {
    $gradle=[IO.File]::ReadAllText((Join-Path $Root 'platform/app/build.gradle'))
    $cargo=[IO.File]::ReadAllText((Join-Path $Root 'Cargo.toml'))
    $lock=[IO.File]::ReadAllText((Join-Path $Root 'Cargo.lock'))
    $v=[regex]::Match($gradle,"(?m)^\s*versionName '([^']+)'\s*$").Groups[1].Value
    $code=[regex]::Match($gradle,'(?m)^\s*versionCode (\d+)\s*$').Groups[1].Value
    $cv=[regex]::Match($cargo,'(?m)^version = "([^"]+)"\s*$').Groups[1].Value
    $lv=[regex]::Match($lock,'(?m)^name = "flint-android"\r?\nversion = "([^"]+)"').Groups[1].Value
    if (-not $v -or -not $code -or $v -cne $cv -or $v -cne $lv) { throw 'Android version files are missing or inconsistent' }
    @{Version=$v;VersionCode=[int]$code}
}
function Resolve-VersionCode($Current,[string]$Version,[int]$Requested=0) {
    if ($Version -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') { throw 'Canonical major.minor.patch required' }
    if ([version]$Version -lt [version]$Current.Version) { throw 'Version downgrade rejected' }
    $code=if ($Version -ceq $Current.Version) { $Current.VersionCode } else { $Current.VersionCode+1 }
    if ($Requested) { $code=$Requested }
    if ($code -le 0 -or $code -gt 2100000000 -or
        ($Version -cne $Current.Version -and $code -le $Current.VersionCode) -or
        ($Version -ceq $Current.Version -and $code -ne $Current.VersionCode)) { throw 'versionCode must advance once, never on a retry' }
    $code
}
function Set-AndroidVersion([string]$Root,[string]$Version,[int]$Code) {
    $edits=@{
        'Cargo.toml'=@('(?m)^version = "[^"]+"',('version = "'+$Version+'"'))
        'Cargo.lock'=@('(?m)(^name = "flint-android"\r?\n)version = "[^"]+"',('${1}version = "'+$Version+'"'))
        'platform/app/build.gradle'=@('(?m)(^\s*versionName )''[^'']+''',('${1}'''+$Version+''''))
    }
    foreach($name in $edits.Keys){
        $path=Join-Path $Root $name;$before=[IO.File]::ReadAllText($path)
        $after=[regex]::Replace($before,$edits[$name][0],$edits[$name][1])
        if($name -eq 'platform/app/build.gradle'){$after=[regex]::Replace($after,'(?m)(^\s*versionCode )\d+',('${1}'+$Code))}
        if($before -cne $after){[IO.File]::WriteAllText($path,$after,[Text.UTF8Encoding]::new($false))}
    }
}
function Invoke-ReleaseTool([string]$File,[string[]]$Arguments,[switch]$Capture) {
    if($Capture){$output=& $File @Arguments 2>&1; if($LASTEXITCODE -ne 0){throw ('Tool failed: '+[IO.Path]::GetFileName($File))};return ($output -join "`n")}
    & $File @Arguments | Out-Host
    if($LASTEXITCODE -ne 0){throw ('Tool failed: '+[IO.Path]::GetFileName($File))}
}
function Get-ReleaseSourceHash([string]$Repo,$Identity) {
    $paths=& git -C $Repo ls-files -- screenshare/android screenshare/src screenshare/ui screenshare/assets screenshare/ring.mp3 screenshare/busy.mp3 screenshare/notification-sound.mp3 .cargo
    if($LASTEXITCODE -ne 0){throw 'Cannot enumerate tracked release inputs'}
    $digest=[Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        foreach($name in ($paths|Sort-Object)) {
            if($name -match '/(docs|tests|preview)/' -or
                ($name -match '/scripts/' -and $name -notmatch '/build-native\.ps1$') -or $name -match '\.md$'){continue}
            $path=Join-Path $Repo $name
            if(-not (Test-Path -LiteralPath $path -PathType Leaf)){throw ('Missing tracked release input: '+$name)}
            $digest.AppendData([Text.Encoding]::UTF8.GetBytes($name+':'+(Get-Sha $path)+"`n"))
        }
        $digest.AppendData([Text.Encoding]::UTF8.GetBytes(($Identity|ConvertTo-Json -Compress)))
        [Convert]::ToHexString($digest.GetHashAndReset()).ToLowerInvariant()
    } finally {$digest.Dispose()}
}
function Get-ApkNativeHash([string]$Apk) {
    $archive=[IO.Compression.ZipFile]::OpenRead($Apk)
    try {
        $entry=$archive.GetEntry('lib/arm64-v8a/libflint_android.so')
        if(-not $entry){throw 'Production ARM64 JNI library missing'}
        $stream=$entry.Open();$sha=[Security.Cryptography.SHA256]::Create()
        try{[Convert]::ToHexString($sha.ComputeHash($stream)).ToLowerInvariant()}finally{$stream.Dispose();$sha.Dispose()}
    } finally {$archive.Dispose()}
}
function Test-ReusableApk($Report,[string]$Fingerprint,[string]$Apk) {
    $Report.ContainsKey('sourceHash') -and $Report.sourceHash -ceq $Fingerprint -and
    $Report.ContainsKey('apkSha256') -and (Test-Path -LiteralPath $Apk) -and
    (Get-Sha $Apk) -ceq $Report.apkSha256
}
function Test-JniChain([string]$Compiled,[string]$JniInput,[string]$Transformed,[string]$Apk) {
    $raw=Get-Sha $Compiled;$inputHash=Get-Sha $JniInput
    $transformedHash=Get-Sha $Transformed;$packaged=Get-ApkNativeHash $Apk
    if($raw -cne $inputHash){throw 'Gradle JNI input is not the current Cargo library'}
    if($transformedHash -cne $packaged){throw 'APK JNI differs from the Gradle output'}
    # Deliberately do NOT compare raw and transformed hashes: strip changes bytes.
    @{Compiled=$raw;Input=$inputHash;Transformed=$transformedHash;Packaged=$packaged}
}
function Sign-AndroidApk([string]$Java,[string]$Signer,[string]$KeyStore,[string]$Credential,[string]$Aligned,[string]$Apk) {
    $secret=Import-Clixml -LiteralPath $Credential
    if($secret -isnot [Management.Automation.PSCredential]){throw 'Existing protected signing credential required'}
    $info=[Diagnostics.ProcessStartInfo]::new();$info.FileName=$Java
    $info.UseShellExecute=$false;$info.CreateNoWindow=$true
    $info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
    foreach($arg in @('-jar',$Signer,'sign','--ks',$KeyStore,'--ks-pass','env:FLINT_RELEASE_PASSWORD','--key-pass','env:FLINT_RELEASE_PASSWORD','--out',$Apk,$Aligned)){$info.ArgumentList.Add($arg)}
    $child=$null
    try {
        $info.Environment['FLINT_RELEASE_PASSWORD']=$secret.GetNetworkCredential().Password
        $child=[Diagnostics.Process]::Start($info)
        [void]$info.Environment.Remove('FLINT_RELEASE_PASSWORD')
        $stdout=$child.StandardOutput.ReadToEndAsync();$stderr=$child.StandardError.ReadToEndAsync()
        $child.WaitForExit();[void]$stdout.GetAwaiter().GetResult();[void]$stderr.GetAwaiter().GetResult()
        if($child.ExitCode -ne 0){throw 'APK signing failed; existing key/credential required'}
    } finally {[void]$info.Environment.Remove('FLINT_RELEASE_PASSWORD');$secret=$null;if($child){$child.Dispose()}}
}
function Assert-ComposeApk([string]$Apk,[string]$Aapt) {
    # Both clients have the same application ID, launcher and signing certificate.
    $tree=Invoke-ReleaseTool $Aapt @('dump','xmltree',$Apk,'AndroidManifest.xml') -Capture
    foreach($component in 'FlintApplication','FlintActivity','MessageConnectionService'){
        if(-not $tree.Contains('android:name(0x01010003)="dev.flint.'+$component+'"')){
            throw "Wrong Android client. Missing Compose component $component"
        }
    }
    $archive=[IO.Compression.ZipFile]::OpenRead($Apk)
    try {
        if($archive.Entries.FullName -match '/libflint_android\.so$'){throw 'Legacy Slint library in Compose release'}
    } finally {$archive.Dispose()}
}
function Build-ComposeApk([string]$Root,[string]$Version,[int]$Code,$Tools,[string]$Aligned) {
    Invoke-ReleaseTool $Tools.Gradle @('-p',"$Root/kotlin",':app:assembleRelease','--offline','--no-daemon','--build-cache',
        "-PflintVersionName=$Version","-PflintVersionCode=$Code")
    $unsigned="$Root/kotlin/app/build/outputs/apk/release/app-arm64-v8a-release-unsigned.apk"
    Assert-ComposeApk $unsigned $Tools.Aapt
    Invoke-ReleaseTool $Tools.Zipalign @('-P','16','4',$unsigned,$Aligned)
}
function Test-AndroidApk([string]$Apk,[string]$Version,[int]$Code,$Tools,$Policy) {
    Assert-ComposeApk $Apk $Tools.Aapt
    $sig=Invoke-ReleaseTool $Tools.Java @('-jar',$Tools.Signer,'verify','--verbose','--print-certs',$Apk) -Capture
    if($sig -notmatch 'Signer #1 certificate SHA-256 digest: ([a-fA-F0-9]{64})'){throw 'Signer digest missing'}
    if($Matches[1].ToLowerInvariant() -cne $Policy.signerSha256 -or $sig -match 'Signer #2'){throw 'Release signer changed'}
    Invoke-ReleaseTool $Tools.Zipalign @('-c','-P','16','4',$Apk)
    $badging=Invoke-ReleaseTool $Tools.Aapt @('dump','badging',$Apk) -Capture
    if($badging -notmatch "package: name='([^']+)' versionCode='(\d+)' versionName='([^']+)'" ){throw 'Package metadata missing'}
    if($Matches[1] -cne $Policy.package -or [int]$Matches[2] -ne $Code -or $Matches[3] -cne $Version){throw 'Package/version mismatch'}
    if($badging -notmatch "(?m)^sdkVersion:'$($Policy.minSdk)'" -or $badging -notmatch "(?m)^native-code: '$($Policy.abi)'\r?$"){throw 'APK ABI/minSdk mismatch'}
    $bytes=(Get-Item -LiteralPath $Apk).Length
    if($bytes -le 0 -or $bytes -gt 128MB){throw 'APK exceeds updater bound'}
    [ordered]@{schema=1;version=$Version;version_code=$Code;url=($Policy.origin+'android/releases/'+$Version+'/Flint-'+$Version+'-arm64.apk');bytes=$bytes;sha256=(Get-Sha $Apk);package=$Policy.package;abi=$Policy.abi;min_sdk=$Policy.minSdk;apk_signer_sha256=$Policy.signerSha256}
}
function Get-HttpsDigest([string]$Uri) {
    $handler=[Net.Http.HttpClientHandler]::new();$handler.AllowAutoRedirect=$false
    $client=[Net.Http.HttpClient]::new($handler);$client.Timeout=[TimeSpan]::FromSeconds(30)
    $token=[Threading.CancellationTokenSource]::new([TimeSpan]::FromSeconds(120))
    $stream=$null;$response=$null;$hash=[Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        $response=$client.GetAsync($Uri,[Net.Http.HttpCompletionOption]::ResponseHeadersRead,$token.Token).GetAwaiter().GetResult()
        if([int]$response.StatusCode -ne 200){throw 'HTTPS download did not return 200'}
        $stream=$response.Content.ReadAsStreamAsync($token.Token).GetAwaiter().GetResult()
        $buffer=[byte[]]::new(1MB);$size=0L
        while(($count=$stream.ReadAsync($buffer,0,$buffer.Length,$token.Token).GetAwaiter().GetResult()) -gt 0){$size+=$count;$hash.AppendData($buffer,0,$count)}
        @{bytes=$size;sha256=[Convert]::ToHexString($hash.GetHashAndReset()).ToLowerInvariant()}
    } finally {$hash.Dispose();if($stream){$stream.Dispose()};if($response){$response.Dispose()};$token.Dispose();$client.Dispose();$handler.Dispose()}
}
