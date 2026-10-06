param(
 [Parameter(Mandatory)][ValidateSet('initialize-key','emit-key','create-certificate')][string]$Action,
 [Parameter(Mandatory)][string]$Directory,
 [string]$RepositoryRoot
)
$ErrorActionPreference='Stop'; Set-StrictMode -Version Latest
$env:DISABLE_TELEMETRY='1'
foreach($secretName in @('SIGNING_CERTIFICATE_PFX_BASE64','SIGNING_CERTIFICATE_PASSWORD','ORBITCHAT_UPDATE_SIGNING_PKCS8_BASE64')){[Environment]::SetEnvironmentVariable($secretName,$null,'Process')}
$repo=[IO.Path]::GetFullPath($(if($RepositoryRoot){$RepositoryRoot}else{Join-Path $PSScriptRoot '../../..'})).TrimEnd('\')
$directoryPath=[IO.Path]::GetFullPath($Directory).TrimEnd('\')
if($directoryPath.Equals($repo,[StringComparison]::OrdinalIgnoreCase) -or $directoryPath.StartsWith($repo+'\',[StringComparison]::OrdinalIgnoreCase)){throw 'Private release material must remain outside the repository'}
if($directoryPath.Length -lt 3 -or $directoryPath[1] -ne ':' -or $directoryPath[0] -notmatch '[A-Za-z]'){throw 'Private material must use a local Windows drive'}
$parent=[IO.DirectoryInfo]::new($directoryPath)
while($parent){if(Test-Path -LiteralPath (Join-Path $parent.FullName '.git')){throw 'Private release material must remain outside every Git checkout'};if($parent.Exists -and ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Private material path must not traverse links'};$parent=$parent.Parent}
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
function Assert-PrivateDirectory {
 $item=Get-Item -LiteralPath $directoryPath
 if(-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unsafe private material directory'}
 $acl=Get-Acl -LiteralPath $directoryPath
 if(-not $acl.AreAccessRulesProtected){throw 'Private material directory must have protected permissions'}
 foreach($rule in $acl.GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])){
  if($rule.AccessControlType -eq 'Allow' -and $rule.IdentityReference.Value -notin @($sid.Value,'S-1-5-18')){throw 'Private material is accessible to another identity'}
 }
}
function New-PrivateDirectory {
 if(-not (Test-Path -LiteralPath $directoryPath)){
  [IO.Directory]::CreateDirectory($directoryPath)|Out-Null
  $acl=Get-Acl -LiteralPath $directoryPath;$acl.SetAccessRuleProtection($true,$false)
  foreach($identity in @($sid,[Security.Principal.SecurityIdentifier]::new('S-1-5-18'))){$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($identity,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))}
  Set-Acl -LiteralPath $directoryPath -AclObject $acl
 }
 Assert-PrivateDirectory
}
function Write-NewBytes([string]$Path,[byte[]]$Bytes){
 $s=[IO.File]::Open($Path,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
 try{$s.Write($Bytes,0,$Bytes.Length);$s.Flush($true)}finally{$s.Dispose()}
}
function Write-PublicJson([string]$Path,$Value){Write-NewBytes $Path ([Text.UTF8Encoding]::new($false).GetBytes(($Value|ConvertTo-Json -Depth 6)))}
$keyFile=Join-Path $directoryPath 'metadata-key.dpapi';$publicFile=Join-Path $directoryPath 'metadata-public.json'
$entropy=[Text.Encoding]::UTF8.GetBytes('OrbitChat private-self-signed update signing key v1')
if($Action -eq 'initialize-key'){
 New-PrivateDirectory
 if((Test-Path -LiteralPath $keyFile) -or (Test-Path -LiteralPath $publicFile)){throw 'Existing release key will not be overwritten'}
 $clear=$null;$generated=$null;$cipher=$null
 try{
  $node=Get-Command node -CommandType Application
  $generated=(& $node.Source -e "const c=require('node:crypto');const p=c.generateKeyPairSync('ed25519');process.stdout.write(JSON.stringify({public:p.publicKey.export({format:'der',type:'spki'}).toString('base64'),private:p.privateKey.export({format:'der',type:'pkcs8'}).toString('base64')}));")|ConvertFrom-Json
  if($LASTEXITCODE -ne 0){throw 'Key provider generation failed'}
  $clear=[Convert]::FromBase64String($generated.private)
  Add-Type -AssemblyName System.Security.Cryptography.ProtectedData
  $cipher=[Security.Cryptography.ProtectedData]::Protect($clear,$entropy,[Security.Cryptography.DataProtectionScope]::CurrentUser)
  Write-NewBytes $keyFile $cipher
  Write-PublicJson $publicFile ([ordered]@{schema=1;profile='private-self-signed';key_id='orbitchat-private-20261006';public_key_spki_base64=$generated.public;private_storage='CurrentUser DPAPI; protected local directory; no plaintext private file'})
  Write-Output 'Created real private-release Ed25519 key; public receipt saved; secret not displayed.'
 }finally{if($clear){[Array]::Clear($clear,0,$clear.Length)};if($cipher){[Array]::Clear($cipher,0,$cipher.Length)};$generated=$null}
}elseif($Action -eq 'emit-key'){
 Assert-PrivateDirectory
 $item=Get-Item -LiteralPath $keyFile
 if($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $item.Length -gt 16384){throw 'Unsafe private key provider file'}
 $clear=$null
 try{Add-Type -AssemblyName System.Security.Cryptography.ProtectedData;$clear=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyFile),$entropy,[Security.Cryptography.DataProtectionScope]::CurrentUser);[Console]::Out.Write([Convert]::ToBase64String($clear))}
 catch{throw 'Private release key provider cannot decrypt its owned key'}
 finally{if($clear){[Array]::Clear($clear,0,$clear.Length)}}
}else{
 New-PrivateDirectory
 $receipt=Join-Path $directoryPath 'certificate-public.json';$cer=Join-Path $directoryPath 'OrbitChat-Private-CodeSigning.cer'
 if((Test-Path -LiteralPath $receipt) -or (Test-Path -LiteralPath $cer)){throw 'Existing signing certificate will not be overwritten'}
 # Persistent non-exportable CNG key in CurrentUser/My; never export a PFX.
 $cert=New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=OrbitChat Private Release' -CertStoreLocation 'Cert:\CurrentUser\My' -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -KeyUsage DigitalSignature -KeyUsageProperty Sign -Provider 'Microsoft Software Key Storage Provider' -NotBefore ([DateTime]::UtcNow.AddMinutes(-5)) -NotAfter ([DateTime]::UtcNow.AddYears(2)) -TextExtension @('2.5.29.19={critical}{text}ca=0')
 $rsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPrivateKey($cert)
 try{
  if($rsa.KeySize -lt 3072 -or $rsa -isnot [Security.Cryptography.RSACng] -or $rsa.Key.ExportPolicy -ne [Security.Cryptography.CngExportPolicies]::None -or @($cert.EnhancedKeyUsageList.ObjectId).Count -ne 1 -or $cert.EnhancedKeyUsageList.ObjectId -notcontains '1.3.6.1.5.5.7.3.3'){throw 'Generated certificate did not meet private release policy'}
  Write-NewBytes $cer ($cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
  Write-PublicJson $receipt ([ordered]@{schema=1;profile='private-self-signed';subject=$cert.Subject;publisher='OrbitChat Private Release';thumbprint=$cert.Thumbprint;algorithm='RSA';bits=$rsa.KeySize;digest='SHA256';eku=@('1.3.6.1.5.5.7.3.3');not_before=$cert.NotBefore.ToUniversalTime().ToString('o');not_after=$cert.NotAfter.ToUniversalTime().ToString('o');store='CurrentUser/My';private_key='Windows CNG non-exportable user key';public_certificate=$cer;certificate_sha256=(Get-FileHash -LiteralPath $cer -Algorithm SHA256).Hash})
  Write-Output ('Created private OrbitChat Code Signing certificate: '+$cert.Thumbprint)
 }finally{if($rsa){$rsa.Dispose()};$cert.Dispose()}
}
