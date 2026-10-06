param(
    [Parameter(Mandatory)][ValidateSet('unsigned', 'final')][string]$Mode,
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][string]$Output,
    [string]$UnsignedManifest,
    [string]$SignedManifest,
    [string]$UnsignedArchive,
    [string]$PublicTrust
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$names = @('orbitchat.exe', 'orbitchat-update.exe')
$publisher='OrbitChat';$allowedThumbprints=@();$privateProfile=$false;$requireTimestamp=$true
if($PublicTrust){
    $publicConfig=Get-Content -LiteralPath $PublicTrust -Raw | ConvertFrom-Json
    $privateProfile=$publicConfig.profile -ceq 'private-self-signed'
    if($publicConfig.profile -cnotin @('production','private-self-signed') -or -not $publicConfig.windowsPublisher -or $publicConfig.windowsPublisher.requireTimestamp -isnot [bool] -or (-not $privateProfile -and -not $publicConfig.windowsPublisher.requireTimestamp)){throw 'Production publisher policy missing'}
    $requireTimestamp=$publicConfig.windowsPublisher.requireTimestamp
    $publisher=$publicConfig.windowsPublisher.name;$allowedThumbprints=@($publicConfig.windowsPublisher.thumbprints)
    if([string]::IsNullOrWhiteSpace($publisher) -or $allowedThumbprints.Count -eq 0){throw 'Production publisher policy missing'}
}
foreach ($key in @('EXPECTED_REPOSITORY', 'EXPECTED_SHA', 'EXPECTED_REF', 'EXPECTED_RUN_ID', 'EXPECTED_RUN_ATTEMPT')) {
    if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($key))) { throw "Missing origin context: $key" }
}
if ($env:EXPECTED_SHA -notmatch '^[a-fA-F0-9]{40}$' -or
    ($env:EXPECTED_REF -cne 'refs/heads/main' -and $env:EXPECTED_REF -cnotlike 'refs/tags/v*' -and -not ($privateProfile -and $env:EXPECTED_REF -cmatch '^refs/heads/(integration|feat/private-self-signed-release|release/0\.1\.1-live|fix/updater-automation-metadata)$'))) { throw 'Untrusted release origin' }
if (Test-Path -LiteralPath $Output) { throw 'Provenance output already exists' }

function Assert-Origin($Manifest, [string]$Stage) {
    if ($Manifest.schema -ne 3 -or $Manifest.runtime -cne 'Rust' -or $Manifest.stage -cne $Stage -or
        $Manifest.repository -cne $env:EXPECTED_REPOSITORY -or $Manifest.commit -cne $env:EXPECTED_SHA -or
        $Manifest.ref -cne $env:EXPECTED_REF -or "$($Manifest.run_id)" -cne $env:EXPECTED_RUN_ID -or
        "$($Manifest.run_attempt)" -cne $env:EXPECTED_RUN_ATTEMPT) { throw 'Native provenance origin mismatch' }
    $actualNames = @($Manifest.executables.PSObject.Properties.Name | Sort-Object)
    if (($actualNames -join '|') -cne (($names | Sort-Object) -join '|')) { throw 'Unexpected executable provenance set' }
}

function Read-NativeArchive([string]$ArchivePath, [string]$Destination) {
    $archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $ArchivePath).Path)
    try {
        if ($archive.Entries.Count -gt 10000 -or ($archive.Entries | Measure-Object -Property Length -Sum).Sum -gt 2GB) { throw 'Native archive bounds exceeded' }
        $paths = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach ($entry in $archive.Entries) {
            $path = $entry.FullName
            if ($path.Length -eq 0 -or $path.Length -gt 240 -or $path -match '[\x00-\x1f\\:*?"<>|]' -or
                (($entry.ExternalAttributes -shr 16) -band 0xf000) -eq 0xa000 -or -not $paths.Add($path)) { throw 'Unsafe native archive namespace' }
            foreach ($part in $path.Split('/')) {
                if ($part -in @('', '.', '..') -or $part.EndsWith('.') -or $part.EndsWith(' ') -or
                    $part -match '^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\.|$)') { throw 'Unsafe native archive path' }
            }
        }
        foreach ($path in $paths) {
            $parts = $path.Split('/')
            for ($i = 1; $i -lt $parts.Count; $i++) {
                if ($paths.Contains(($parts[0..($i - 1)] -join '/'))) { throw 'Native file/directory namespace overlap' }
            }
        }
        New-Item -ItemType Directory -Path $Destination | Out-Null
        foreach ($entry in $archive.Entries) {
            $target = Join-Path $Destination $entry.FullName
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $target, $false)
        }
    } finally { $archive.Dispose() }
    foreach ($name in @('native-install.json') + $names) {
        if (-not (Test-Path -LiteralPath (Join-Path $Destination $name) -PathType Leaf)) { throw 'Native inventory or executable missing' }
    }
    $inventory = Get-Content -LiteralPath (Join-Path $Destination 'native-install.json') -Raw | ConvertFrom-Json
    if ($inventory.schema -isnot [long] -and $inventory.schema -isnot [int]) { throw 'Native inventory schema must be an integer' }
    if ($inventory.schema -ne 1 -or $inventory.name -cne 'OrbitChat' -or $inventory.runtime -cne 'Rust' -or
        $inventory.version -isnot [string] -or [string]::IsNullOrWhiteSpace($inventory.version) -or
        $inventory.files -isnot [array]) { throw 'Wrong native inventory' }
    $owned = [Collections.Generic.Dictionary[string, object]]::new([StringComparer]::Ordinal)
    foreach ($item in $inventory.files) {
        if ($item.path -isnot [string] -or $item.path -ceq 'native-install.json' -or -not $paths.Contains($item.path) -or $owned.ContainsKey($item.path) -or
            ($item.size -isnot [long] -and $item.size -isnot [int]) -or $item.size -lt 0 -or
            $item.sha256 -isnot [string] -or $item.sha256 -notmatch '^[a-fA-F0-9]{64}$' -or $item.executable -isnot [bool]) { throw 'Invalid owned-file inventory entry' }
        $file = Join-Path $Destination $item.path
        if ((Get-Item -LiteralPath $file).Length -ne $item.size -or
            (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ine $item.sha256) { throw 'Native owned-file integrity mismatch' }
        $owned.Add($item.path, $item)
    }
    # Ordinal comparison rejects inventory case aliases even on a Windows filesystem.
    if ($owned.Count -ne $paths.Count - 1) { throw 'Native owned-file set mismatch' }
    foreach ($path in $paths) {
        if ($path -cne 'native-install.json' -and -not $owned.ContainsKey($path)) { throw 'Native owned-file set mismatch' }
    }
    return [pscustomobject]@{ Inventory = $inventory; Owned = $owned; Root = $Destination }
}

$tempRoot = [IO.Path]::GetFullPath((Join-Path ([IO.Path]::GetTempPath()) ('orbitchat-release-verify-' + [guid]::NewGuid().ToString('N'))))
New-Item -ItemType Directory -Path $tempRoot | Out-Null
try {
    $payloadInfo = Read-NativeArchive $Payload (Join-Path $tempRoot 'payload')
    $manifest = [ordered]@{
        schema = 3; runtime = 'Rust'; stage = $Mode
        repository = $env:EXPECTED_REPOSITORY; commit = $env:EXPECTED_SHA; ref = $env:EXPECTED_REF
        run_id = $env:EXPECTED_RUN_ID; run_attempt = $env:EXPECTED_RUN_ATTEMPT
        archive_sha256 = (Get-FileHash -LiteralPath $Payload -Algorithm SHA256).Hash.ToLowerInvariant()
        inventory_sha256 = (Get-FileHash -LiteralPath (Join-Path $payloadInfo.Root 'native-install.json') -Algorithm SHA256).Hash.ToLowerInvariant()
        executables = [ordered]@{}
    }
    if ($Mode -eq 'final') {
        if (-not $UnsignedManifest -or -not $SignedManifest -or -not $UnsignedArchive) { throw 'Final verification requires both provenance files and original archive' }
        $original = Get-Content -LiteralPath $UnsignedManifest -Raw | ConvertFrom-Json
        $signed = Get-Content -LiteralPath $SignedManifest -Raw | ConvertFrom-Json
        Assert-Origin $original 'unsigned'
        Assert-Origin $signed 'signed'
        if ((Get-FileHash -LiteralPath $UnsignedArchive -Algorithm SHA256).Hash -ine $original.archive_sha256 -or
            $signed.unsigned_archive_sha256 -cne $original.archive_sha256 -or $signed.inventory_sha256 -cne $original.inventory_sha256) { throw 'Original archive binding mismatch' }
        $originalInfo = Read-NativeArchive $UnsignedArchive (Join-Path $tempRoot 'unsigned')
        if ((Get-FileHash -LiteralPath (Join-Path $originalInfo.Root 'native-install.json') -Algorithm SHA256).Hash -ine $original.inventory_sha256 -or
            $payloadInfo.Inventory.version -cne $originalInfo.Inventory.version -or $payloadInfo.Owned.Count -ne $originalInfo.Owned.Count) { throw 'Original inventory binding mismatch' }
        foreach ($entry in $originalInfo.Owned.GetEnumerator()) {
            if (-not $payloadInfo.Owned.ContainsKey($entry.Key)) { throw 'Final owned-file set differs from original' }
            $actual = $payloadInfo.Owned[$entry.Key]
            if ($actual.executable -ne $entry.Value.executable) { throw 'Final owned-file executable flag changed' }
            if ($entry.Key -cnotin $names -and ($actual.size -ne $entry.Value.size -or $actual.sha256 -ine $entry.Value.sha256)) { throw 'Non-executable payload changed during signing' }
        }
        $manifest.unsigned_archive_sha256 = $original.archive_sha256
    }
    foreach ($name in $names) {
        $file = Join-Path $payloadInfo.Root $name
        $signature = Get-AuthenticodeSignature -LiteralPath $file
        $entry = $payloadInfo.Owned[$name]
        if ($Mode -eq 'unsigned') {
            if ($signature.Status -ne 'NotSigned') { throw 'Native input must be unsigned' }
        } else {
            $unsignedEntry = $original.executables.PSObject.Properties[$name].Value
            $signedEntry = $signed.executables.PSObject.Properties[$name].Value
            if ($unsignedEntry.sha256 -ine $originalInfo.Owned[$name].sha256 -or $unsignedEntry.size -ne $originalInfo.Owned[$name].size -or
                (Get-AuthenticodeSignature -LiteralPath (Join-Path $originalInfo.Root $name)).Status -ne 'NotSigned') { throw 'Original executable provenance mismatch' }
            if ($entry.sha256 -ine $signedEntry.sha256 -or $entry.size -ne $signedEntry.size -or $signature.Status -ne 'Valid' -or
                $signature.SignerCertificate.GetNameInfo([Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) -cne $publisher -or
                $signature.SignerCertificate.Thumbprint -cne $signedEntry.certificate_thumbprint) { throw 'Final native Authenticode validation failed' }
            if($PublicTrust -and ($signature.SignerCertificate.Thumbprint -notin $allowedThumbprints -or ($requireTimestamp -and -not $signature.TimeStamperCertificate))){throw 'Final production publisher/timestamp mismatch'}
        }
        $manifest.executables[$name] = [ordered]@{ sha256 = $entry.sha256.ToLowerInvariant(); size = $entry.size; status = [string]$signature.Status }
    }
    $manifest | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Output -Encoding utf8
} finally {
    $safePrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar + 'orbitchat-release-verify-'
    if (-not $tempRoot.StartsWith($safePrefix, [StringComparison]::OrdinalIgnoreCase)) { throw 'Temporary verification cleanup escaped its root' }
    Remove-Item -LiteralPath $tempRoot -Recurse -Force
}
