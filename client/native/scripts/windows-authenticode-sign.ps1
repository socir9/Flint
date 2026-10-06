param(
    [Parameter(Mandatory)][string]$InputDirectory,
    [Parameter(Mandatory)][string]$PublicTrust,
    [Parameter(Mandatory)][string]$Output,
    [string]$TimestampUrl='http://timestamp.digicert.com',
    [ValidateSet('native-runtime','installer')][string]$SigningPurpose='native-runtime',
    [ValidateSet('','setup','uninstaller')][string]$InstallerRole='',
    [string]$InstallerVersion=''
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$env:DISABLE_TELEMETRY='1'
# Autoload only the shell's installed Microsoft modules in the credential child.
$env:PSModulePath=Join-Path $PSHOME 'Modules'
if(-not(Test-Path Variable:SigningPurpose)){$SigningPurpose='native-runtime'}
if($SigningPurpose -ceq 'native-runtime'){$names=@('orbitchat.exe','orbitchat-update.exe')}
elseif($SigningPurpose -ceq 'installer'){
    if($InstallerRole -cnotin @('setup','uninstaller') -or $InstallerVersion -cnotmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or $InstallerVersion.Length -gt 64){throw 'Explicit installer role and canonical version required'}
    $stem=if($InstallerRole -ceq 'setup'){'OrbitChat-Setup-'}else{'OrbitChat-Uninstall-'}
    $names=@($stem+$InstallerVersion+'-x86_64.exe')
    $inputItem=Get-Item -LiteralPath $InputDirectory
    if(-not $inputItem.PSIsContainer -or ($inputItem.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unsafe installer signing directory'}
    $entries=@(Get-ChildItem -LiteralPath $InputDirectory -Force)
    if($entries.Count -ne 1 -or $entries[0].Name -cne $names[0]){throw 'Installer signing accepts exactly its one owned bootstrap executable'}
}else{throw 'Unknown signing purpose'}
$config=Get-Content -LiteralPath $PublicTrust -Raw | ConvertFrom-Json
$privateProfile=$config.profile -ceq 'private-self-signed'
if($config.profile -cnotin @('production','private-self-signed') -or -not $config.windowsPublisher -or
   $config.windowsPublisher.requireTimestamp -isnot [bool] -or (-not $privateProfile -and -not $config.windowsPublisher.requireTimestamp) -or @($config.windowsPublisher.thumbprints).Count -eq 0){throw 'Production publisher policy is incomplete'}
$policy=$config.windowsPublisher
function Assert-SigningCertificate($Certificate){
    $now=[DateTime]::UtcNow
    if(-not $Certificate.HasPrivateKey -or $Certificate.NotBefore.ToUniversalTime() -gt $now -or $Certificate.NotAfter.ToUniversalTime() -le $now -or
       (-not $privateProfile -and $Certificate.Subject -eq $Certificate.Issuer) -or $Certificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName,$false) -cne $policy.name -or
       $Certificate.Thumbprint -notin $policy.thumbprints -or $Certificate.EnhancedKeyUsageList.ObjectId -notcontains '1.3.6.1.5.5.7.3.3'){throw 'Production certificate validity/publisher/key usage rejected'}
    if($privateProfile){
        $rsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPublicKey($Certificate)
        try{if($Certificate.Subject -cne $Certificate.Issuer -or -not $rsa -or $rsa.KeySize -lt 3072 -or $Certificate.SignatureAlgorithm.Value -cne '1.2.840.113549.1.1.11' -or @($Certificate.EnhancedKeyUsageList.ObjectId).Count -ne 1){throw 'Private signing certificate is not an exact self-signed RSA Code Signing leaf'}}finally{if($rsa){$rsa.Dispose()}}
        $privateRsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($Certificate)
        try{if($privateRsa -isnot [Security.Cryptography.RSACng] -or $privateRsa.Key.ExportPolicy -ne [Security.Cryptography.CngExportPolicies]::None -or $privateRsa.Key.IsMachineKey -or $privateRsa.Key.IsEphemeral -or $privateRsa.Key.Provider.Provider -cne 'Microsoft Software Key Storage Provider'){throw 'Private signing requires a persisted non-exportable CurrentUser software CNG key'}}finally{if($privateRsa){$privateRsa.Dispose()}}
        foreach($trustStore in @('Root','TrustedPublisher')){
            $trusted=Get-Item -LiteralPath ('Cert:/CurrentUser/'+$trustStore+'/'+$Certificate.Thumbprint)
            if($trusted.HasPrivateKey -or [Convert]::ToBase64String($trusted.RawData) -cne [Convert]::ToBase64String($Certificate.RawData)){throw 'Private signing certificate needs exact public-only CurrentUser trust'}
        }
    }
    $chain=[Security.Cryptography.X509Certificates.X509Chain]::new()
    try{$chain.ChainPolicy.RevocationMode=if($privateProfile){[Security.Cryptography.X509Certificates.X509RevocationMode]::NoCheck}else{[Security.Cryptography.X509Certificates.X509RevocationMode]::Online};$chain.ChainPolicy.UrlRetrievalTimeout=[TimeSpan]::FromSeconds(30);if(-not $chain.Build($Certificate)){throw 'Production certificate chain is not trusted'}}finally{$chain.Dispose()}
}
$tsa=[uri]$TimestampUrl
if($tsa.Scheme -cnotin @('http','https') -or $tsa.UserInfo -or $tsa.Query -or $tsa.Fragment){throw 'Invalid timestamp service policy'}
if(Test-Path -LiteralPath $Output){throw 'Signing provenance output already exists'}
foreach($name in $names){
    $file=Join-Path $InputDirectory $name
    $item=Get-Item -LiteralPath $file
    if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){throw 'Unsafe native signing input'}
    if((Get-AuthenticodeSignature -LiteralPath $file).Status -ne 'NotSigned'){throw 'Native signing requires verified unsigned input'}
}
$toolRoot=Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
$tool=Get-ChildItem -LiteralPath $toolRoot -Filter signtool.exe -Recurse -File |
    Where-Object {$_.Directory.Name -eq 'x64'} | Sort-Object FullName -Descending | Select-Object -First 1
if(-not $tool){throw 'Microsoft SignTool is unavailable'}
$toolSignature=Get-AuthenticodeSignature -LiteralPath $tool.FullName
if($toolSignature.Status -ne 'Valid' -or $toolSignature.SignerCertificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName,$false) -cne 'Microsoft Corporation'){throw 'Microsoft SignTool OS trust verification failed'}
$encoded=$env:SIGNING_CERTIFICATE_PFX_BASE64
$password=$env:SIGNING_CERTIFICATE_PASSWORD
$storeThumbprint=$env:SIGNING_CERTIFICATE_THUMBPRINT
# Private values are consumed only here and never inherited by SignTool.
foreach($key in @('SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD')){[Environment]::SetEnvironmentVariable($key,$null,'Process')}
$storeName='My';$temporaryStore=$null;$certificate=$null;$ownedKey=$null;$ownedKeyName=$null;$imported=$false;$ephemeral=$null;$bytes=$null
try {
    if($privateProfile -and -not $storeThumbprint){throw 'Private signing requires CurrentUser/My CNG thumbprint; PFX provider is prohibited'}
    if($storeThumbprint){$certificate=Get-Item -LiteralPath ('Cert:/CurrentUser/My/'+$storeThumbprint)}
    elseif(-not [string]::IsNullOrWhiteSpace($encoded) -and -not [string]::IsNullOrWhiteSpace($password)){
        try{$bytes=[Convert]::FromBase64String($encoded);$ephemeral=[Security.Cryptography.X509Certificates.X509Certificate2]::new($bytes,$password,[Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet)}
        catch{throw 'Production PFX/password is invalid'}
        # Reject invalid/expired/untrusted material before persisting any key.
        Assert-SigningCertificate $ephemeral
        $ephemeralRsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($ephemeral)
        if(-not $ephemeralRsa){throw 'PFX must contain a software RSA signing key'}
        $ephemeralRsa.Dispose()
        $existing=Get-ChildItem Cert:/CurrentUser/My | Where-Object {$_.Thumbprint -eq $ephemeral.Thumbprint -and $_.HasPrivateKey} | Select-Object -First 1
        if($existing){$certificate=$existing}
        else{
            $crypto=Join-Path $env:APPDATA 'Microsoft/Crypto';$prior=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
            foreach($dir in @((Join-Path $crypto 'Keys'),(Join-Path $crypto ('RSA/'+[Security.Principal.WindowsIdentity]::GetCurrent().User.Value)))){
                if(Test-Path -LiteralPath $dir){Get-ChildItem -LiteralPath $dir -File | ForEach-Object {[void]$prior.Add($_.Name)}}
            }
            $certificate=[Security.Cryptography.X509Certificates.X509Certificate2]::new($bytes,$password,([Security.Cryptography.X509Certificates.X509KeyStorageFlags]::UserKeySet -bor [Security.Cryptography.X509Certificates.X509KeyStorageFlags]::PersistKeySet))
            $ownedKey=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($certificate)
            if($ownedKey -is [Security.Cryptography.RSACng]){$ownedKeyName=$ownedKey.Key.UniqueName}
            elseif($ownedKey -is [Security.Cryptography.RSACryptoServiceProvider]){$ownedKeyName=$ownedKey.CspKeyContainerInfo.UniqueKeyContainerName}
            else{throw 'PFX must use an isolated software RSA signing provider'}
            if($prior.Contains($ownedKeyName)){throw 'Imported signing key overlaps pre-existing protected material'}
            $imported=$true;$storeName='OrbitChatRelease-'+[guid]::NewGuid().ToString('N')
            $temporaryStore=[Security.Cryptography.X509Certificates.X509Store]::new($storeName,[Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser)
            $temporaryStore.Open([Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite);$temporaryStore.Add($certificate)
        }
        $ephemeral.Dispose();$ephemeral=$null;[Array]::Clear($bytes,0,$bytes.Length);$bytes=$null
    }else{throw 'Production signing credential material is unavailable'}
    $encoded=$null;$password=$null
    Assert-SigningCertificate $certificate
    $result=[ordered]@{schema=1;profile=$config.profile;timestamp_service=$(if($policy.requireTimestamp){$TimestampUrl}else{$null});digest='SHA256';executables=[ordered]@{}}
    foreach($name in $names){
        $file=Join-Path $InputDirectory $name
        # Password/PFX values are never argv, stdout or a package payload.
        if($policy.requireTimestamp){& $tool.FullName sign /s $storeName /sha1 $certificate.Thumbprint /fd SHA256 /td SHA256 /tr $TimestampUrl $file | Out-Null}
        else{& $tool.FullName sign /s $storeName /sha1 $certificate.Thumbprint /fd SHA256 $file | Out-Null}
        if($LASTEXITCODE -ne 0){throw 'Production SignTool signing/timestamp failed'}
        if($policy.requireTimestamp){& $tool.FullName verify /pa /all /tw $file | Out-Null}
        else{& $tool.FullName verify /pa /all $file | Out-Null}
        if($LASTEXITCODE -ne 0){throw 'OS certificate-chain/timestamp verification failed'}
        $signature=Get-AuthenticodeSignature -LiteralPath $file
        if($signature.Status -ne 'Valid' -or ($policy.requireTimestamp -and -not $signature.TimeStamperCertificate) -or $signature.SignerCertificate.Thumbprint -cne $certificate.Thumbprint){throw 'Production Authenticode trust verification failed'}
        $result.executables[$name]=[ordered]@{sha256=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant();size=(Get-Item -LiteralPath $file).Length;certificate_thumbprint=$certificate.Thumbprint;status='Valid';timestamp=([bool]$signature.TimeStamperCertificate)}
    }
    $json=[Text.UTF8Encoding]::new($false).GetBytes(($result | ConvertTo-Json -Depth 6))
    $stream=[IO.File]::Open($Output,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try{$stream.Write($json,0,$json.Length);$stream.Flush($true)}finally{$stream.Dispose()}
}finally{
    $encoded=$null;$password=$null
    if($ephemeral){$ephemeral.Dispose()};if($bytes){[Array]::Clear($bytes,0,$bytes.Length)}
    if($temporaryStore){if($certificate){$temporaryStore.Remove($certificate)};$temporaryStore.Close()}
    if($imported -and $ownedKey){
        if($ownedKey -is [Security.Cryptography.RSACng]){$ownedKey.Key.Delete()}
        elseif($ownedKey -is [Security.Cryptography.RSACryptoServiceProvider]){$ownedKey.PersistKeyInCsp=$false;$ownedKey.Clear()}
    }
    if($ownedKey){$ownedKey.Dispose()};if($certificate){$certificate.Dispose()}
    foreach($key in @('SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD')){[Environment]::SetEnvironmentVariable($key,$null,'Process')}
}
