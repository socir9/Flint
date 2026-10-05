param(
    [Parameter(Mandatory)][string]$InputDirectory,
    [Parameter(Mandatory)][string]$PublicTrust,
    [Parameter(Mandatory)][string]$Output,
    [string]$TimestampUrl='http://timestamp.digicert.com'
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$env:DISABLE_TELEMETRY='1'
# Autoload only the shell's installed Microsoft modules in the credential child.
$env:PSModulePath=Join-Path $PSHOME 'Modules'
$names=@('orbitchat.exe','orbitchat-update.exe')
$config=Get-Content -LiteralPath $PublicTrust -Raw | ConvertFrom-Json
if($config.profile -cne 'production' -or -not $config.windowsPublisher -or
   -not $config.windowsPublisher.requireTimestamp -or @($config.windowsPublisher.thumbprints).Count -eq 0){throw 'Production publisher policy is incomplete'}
$policy=$config.windowsPublisher
function Assert-SigningCertificate($Certificate){
    $now=[DateTime]::UtcNow
    if(-not $Certificate.HasPrivateKey -or $Certificate.NotBefore.ToUniversalTime() -gt $now -or $Certificate.NotAfter.ToUniversalTime() -le $now -or
       $Certificate.Subject -eq $Certificate.Issuer -or $Certificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName,$false) -cne $policy.name -or
       $Certificate.Thumbprint -notin $policy.thumbprints -or $Certificate.EnhancedKeyUsageList.ObjectId -notcontains '1.3.6.1.5.5.7.3.3'){throw 'Production certificate validity/publisher/key usage rejected'}
    $chain=[Security.Cryptography.X509Certificates.X509Chain]::new()
    try{$chain.ChainPolicy.RevocationMode=[Security.Cryptography.X509Certificates.X509RevocationMode]::Online;$chain.ChainPolicy.UrlRetrievalTimeout=[TimeSpan]::FromSeconds(30);if(-not $chain.Build($Certificate)){throw 'Production certificate chain is not trusted'}}finally{$chain.Dispose()}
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
    $result=[ordered]@{schema=1;timestamp_service=$TimestampUrl;digest='SHA256';executables=[ordered]@{}}
    foreach($name in $names){
        $file=Join-Path $InputDirectory $name
        # Password/PFX values are never argv, stdout or a package payload.
        & $tool.FullName sign /s $storeName /sha1 $certificate.Thumbprint /fd SHA256 /td SHA256 /tr $TimestampUrl $file | Out-Null
        if($LASTEXITCODE -ne 0){throw 'Production SignTool signing/timestamp failed'}
        & $tool.FullName verify /pa /all /tw $file | Out-Null
        if($LASTEXITCODE -ne 0){throw 'OS certificate-chain/timestamp verification failed'}
        $signature=Get-AuthenticodeSignature -LiteralPath $file
        if($signature.Status -ne 'Valid' -or -not $signature.TimeStamperCertificate -or $signature.SignerCertificate.Thumbprint -cne $certificate.Thumbprint){throw 'Production Authenticode trust verification failed'}
        $result.executables[$name]=[ordered]@{sha256=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant();size=(Get-Item -LiteralPath $file).Length;certificate_thumbprint=$certificate.Thumbprint;status='Valid';timestamp=$true}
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
