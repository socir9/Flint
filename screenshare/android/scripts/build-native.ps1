param(
    [string]$Sdk=$env:ANDROID_SDK_ROOT,
    [string]$NdkVersion='27.2.12479018',
    [string]$TargetDirectory=$env:CARGO_TARGET_DIR,
    [ValidateRange(1,64)][int]$Jobs=4,
    [switch]$UiPreview
)
$ErrorActionPreference='Stop'
if (-not $Sdk) { throw 'Set ANDROID_SDK_ROOT or pass -Sdk.' }
$project=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$ndk=Join-Path $Sdk "ndk/$NdkVersion"
$toolchain=Join-Path $ndk 'toolchains/llvm/prebuilt/windows-x86_64/bin'
$linker=Join-Path $toolchain 'aarch64-linux-android28-clang.cmd'
if (-not (Test-Path -LiteralPath $linker)) { throw 'Install the configured Android NDK.' }
if (-not $TargetDirectory) { $TargetDirectory=Join-Path $project '../../target' }
$env:DISABLE_TELEMETRY='1'
$env:ANDROID_HOME=[IO.Path]::GetFullPath($Sdk)
$env:ANDROID_SDK_ROOT=$env:ANDROID_HOME
$env:ANDROID_NDK_HOME=$ndk
$env:ANDROID_NDK=$ndk
$env:ANDROID_JAR=Join-Path $Sdk 'platforms/android-35/android.jar'
$env:CARGO_TARGET_DIR=[IO.Path]::GetFullPath($TargetDirectory)
$env:CARGO_BUILD_JOBS=[string]$Jobs
$env:CARGO_INCREMENTAL='0'
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$linker
$env:CC_aarch64_linux_android=$linker
$env:AR_aarch64_linux_android=Join-Path $toolchain 'llvm-ar.exe'
$previewArguments=if($UiPreview){@('--features','ui-preview')}else{@()}
& cargo rustc --offline --locked --manifest-path (Join-Path $project 'Cargo.toml') --target aarch64-linux-android --release --lib @previewArguments -- -C link-arg=-Wl,-z,max-page-size=16384
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$nativeSource=if($UiPreview){'uiPreview'}else{'main'}
$destination=Join-Path $project "platform/app/src/$nativeSource/jniLibs/arm64-v8a"
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$library=Join-Path $env:CARGO_TARGET_DIR 'aarch64-linux-android/release/libflint_android.so'
$installed=Join-Path $destination 'libflint_android.so'
# Do not touch Gradle's input when Cargo reused the same library.
if (-not (Test-Path -LiteralPath $installed) -or
    (Get-FileHash -LiteralPath $library).Hash -cne (Get-FileHash -LiteralPath $installed).Hash) {
    Copy-Item -LiteralPath $library -Destination $installed
}
