param(
 [Parameter(Mandatory)][ValidateSet('Install','Verify','Remove')][string]$Action,
 [Parameter(Mandatory)][string]$Certificate,
 [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{40}$')][string]$Thumbprint,
 [string]$Report
)
$ErrorActionPreference='Stop';Set-StrictMode -Version Latest
$env:DISABLE_TELEMETRY='1';$env:PSModulePath=Join-Path $PSHOME 'Modules'
$source=Get-Item -LiteralPath $Certificate
if($source.PSIsContainer -or ($source.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $source.Length -gt 16384){throw 'Unsafe public certificate file'}
$cert=[Security.Cryptography.X509Certificates.X509Certificate2]::new([IO.File]::ReadAllBytes($source.FullName))
$public=$null;$rsa=$null
try{
 $rsa=[Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPublicKey($cert)
 $eku=@($cert.Extensions|Where-Object {$_.Oid.Value -eq '2.5.29.37'})
 $usage=@($cert.Extensions|Where-Object {$_.Oid.Value -eq '2.5.29.15'})
 $basic=@($cert.Extensions|Where-Object {$_.Oid.Value -eq '2.5.29.19'})
 if($cert.HasPrivateKey -or $cert.Thumbprint -cne $Thumbprint.ToUpperInvariant() -or $cert.Subject -cne $cert.Issuer -or -not $rsa -or $rsa.KeySize -lt 3072 -or $cert.SignatureAlgorithm.Value -cne '1.2.840.113549.1.1.11' -or
    $eku.Count -ne 1 -or @($eku[0].EnhancedKeyUsages).Count -ne 1 -or $eku[0].EnhancedKeyUsages[0].Value -cne '1.3.6.1.5.5.7.3.3' -or
    $usage.Count -ne 1 -or $usage[0].KeyUsages -ne [Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature -or $basic.Count -ne 1 -or $basic[0].CertificateAuthority){throw 'Public certificate does not match the pinned private Code Signing policy'}
 if($Action -ne 'Remove' -and ($cert.NotBefore.ToUniversalTime() -gt [DateTime]::UtcNow -or $cert.NotAfter.ToUniversalTime() -le [DateTime]::UtcNow)){throw 'Public certificate is not currently valid'}
 Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OrbitChatCertificateSelfSignature {
 [DllImport("crypt32.dll",SetLastError=true)] static extern IntPtr CertCreateCertificateContext(uint e,byte[] b,uint n);
 [DllImport("crypt32.dll",SetLastError=true)] static extern bool CryptVerifyCertificateSignatureEx(IntPtr p,uint e,uint s,IntPtr subject,uint i,IntPtr issuer,uint f,IntPtr r);
 [DllImport("crypt32.dll")] static extern bool CertFreeCertificateContext(IntPtr c);
 public static bool Verify(byte[] raw){IntPtr c=CertCreateCertificateContext(0x10001,raw,(uint)raw.Length);if(c==IntPtr.Zero)return false;try{return CryptVerifyCertificateSignatureEx(IntPtr.Zero,0x10001,2,c,2,c,0,IntPtr.Zero);}finally{CertFreeCertificateContext(c);}}
}
'@
 if(-not [OrbitChatCertificateSelfSignature]::Verify($cert.RawData)){throw 'Public certificate self signature is invalid'}
 $public=[Security.Cryptography.X509Certificates.X509Certificate2]::new($cert.RawData)
 $stores=[ordered]@{}
 foreach($name in @('Root','TrustedPublisher')){
  $store=[Security.Cryptography.X509Certificates.X509Store]::new($name,[Security.Cryptography.X509Certificates.StoreLocation]::CurrentUser)
  $flags=if($Action -eq 'Verify'){[Security.Cryptography.X509Certificates.OpenFlags]::ReadOnly}else{[Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite}
  try{
   $store.Open($flags);$matched=@($store.Certificates|Where-Object {$_.Thumbprint -ceq $cert.Thumbprint})
   foreach($existing in $matched){if($existing.HasPrivateKey -or [Convert]::ToBase64String($existing.RawData) -cne [Convert]::ToBase64String($cert.RawData)){throw 'Existing trust entry differs; preserve it'}}
   $wasPresent=$matched.Count -gt 0
   if($Action -eq 'Install' -and -not $wasPresent){$store.Add($public)}
   elseif($Action -eq 'Remove'){foreach($existing in $matched){$store.Remove($existing)}}
   $remaining=@($store.Certificates|Where-Object {$_.Thumbprint -ceq $cert.Thumbprint})
   if($Action -ne 'Remove' -and $remaining.Count -eq 0){throw 'Expected exact CurrentUser public trust entry is absent'}
   if($Action -eq 'Remove' -and $remaining.Count -ne 0){throw 'Exact trust removal did not complete'}
   $stores[$name]=[ordered]@{scope='CurrentUser';present=($remaining.Count -gt 0);was_present=$wasPresent;private_key=$false}
  }finally{$store.Dispose()}
 }
 $result=[ordered]@{schema=1;action=$Action;subject=$cert.Subject;thumbprint=$cert.Thumbprint;certificate_sha256=(Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash;stores=$stores;private_key_store_preserved='CurrentUser/My';local_machine_modified=$false}
 $json=$result|ConvertTo-Json -Depth 5
 if($Report){$bytes=[Text.UTF8Encoding]::new($false).GetBytes($json);$file=[IO.File]::Open($Report,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None);try{$file.Write($bytes,0,$bytes.Length);$file.Flush($true)}finally{$file.Dispose()}}
 $json
}finally{if($rsa){$rsa.Dispose()};if($public){$public.Dispose()};$cert.Dispose()}
