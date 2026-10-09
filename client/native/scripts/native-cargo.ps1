param([Parameter(ValueFromRemainingArguments=$true)][string[]]$CargoArguments,[string[]]$CommandArguments)
$ErrorActionPreference='Stop'
$env:DISABLE_TELEMETRY='1'
# Local quality/API entry points use the same profile as CI. Respect explicit
# developer overrides; a missing environment must not rebuild the whole SDK
# with default debuginfo and an unbounded native compiler fanout.
foreach($nativeSetting in @{
    CARGO_BUILD_JOBS='2'; CARGO_INCREMENTAL='0';
    CARGO_PROFILE_DEV_DEBUG='0'; CARGO_PROFILE_TEST_DEBUG='0'
}.GetEnumerator()) {
    if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($nativeSetting.Key,'Process'))) {
        [Environment]::SetEnvironmentVariable($nativeSetting.Key,$nativeSetting.Value,'Process')
    }
}
$nativeRoot=Split-Path -Parent $PSScriptRoot
$repoRoot=Split-Path -Parent (Split-Path -Parent $nativeRoot)
$gstRoot=if([string]::IsNullOrWhiteSpace($env:ORBITCHAT_GSTREAMER_SDK)){Join-Path $repoRoot '.tmp/native-deps/gstreamer'}else{[IO.Path]::GetFullPath($env:ORBITCHAT_GSTREAMER_SDK)}
$env:ORBITCHAT_GSTREAMER_SDK=$gstRoot
if(-not(Test-Path -LiteralPath (Join-Path $gstRoot 'lib/gstreamer-1.0.lib'))){throw 'Prepare the official GStreamer SDK archives with prepare-gstreamer-windows.py first'}
$env:PATH=(Join-Path $gstRoot 'bin')+';'+$env:PATH
$env:GST_PLUGIN_SYSTEM_PATH_1_0=Join-Path $gstRoot 'lib/gstreamer-1.0'
$env:GST_REGISTRY=Join-Path $gstRoot 'native-registry.bin'
foreach($dependency in @('GLIB_2_0','GOBJECT_2_0','GIO_2_0','GMODULE_2_0','GSTREAMER_1_0','GSTREAMER_BASE_1_0','GSTREAMER_APP_1_0','GSTREAMER_AUDIO_1_0','GSTREAMER_VIDEO_1_0')){
    $libraryName=switch($dependency){'GSTREAMER_BASE_1_0'{'gstbase-1.0'} 'GSTREAMER_APP_1_0'{'gstapp-1.0'} 'GSTREAMER_AUDIO_1_0'{'gstaudio-1.0'} 'GSTREAMER_VIDEO_1_0'{'gstvideo-1.0'} default{$dependency.ToLowerInvariant() -replace '_([0-9])_([0-9])','-$1.$2'}}
    [Environment]::SetEnvironmentVariable(('SYSTEM_DEPS_'+$dependency+'_NO_PKG_CONFIG'),'1','Process')
    [Environment]::SetEnvironmentVariable(('SYSTEM_DEPS_'+$dependency+'_LIB'),$libraryName,'Process')
    [Environment]::SetEnvironmentVariable(('SYSTEM_DEPS_'+$dependency+'_SEARCH_NATIVE'),(Join-Path $gstRoot 'lib'),'Process')
}
Push-Location -LiteralPath $nativeRoot
try {
    if($CommandArguments.Count -gt 0){$commandTail=@($CommandArguments | Select-Object -Skip 1); & $CommandArguments[0] @commandTail}else{& cargo @CargoArguments}
    $nativeTaskExitCode=$LASTEXITCODE
} finally {
    Pop-Location
}
exit $nativeTaskExitCode
