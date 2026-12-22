# Type-checks the shipped runtime for the cross-platform expansion's targets
# on Windows, without a device. macOS and Linux: scripts/check-targets.sh,
# which explains the targets and what each needs. See
# docs/architecture/portability.md ("Other targets").
#
#   powershell -ExecutionPolicy Bypass -File scripts\check-targets.ps1 [-Strict] [target...]
#
# This is `cargo check`: it proves the code compiles for the target, not that
# it runs there. Android needs `rustup target add <target>` and the NDK
# (ANDROID_NDK_HOME or ANDROID_NDK_ROOT). iOS needs Xcode, so it is always
# SKIPPED here; ARM64 Linux is SKIPPED unless CC_aarch64_unknown_linux_gnu is
# set. A SKIP fails the run only with -Strict. The two feature checks
# (Android builds NativeActivity, iOS has no Luau code generator) need no
# toolchain and always run. The summary is saved to target\target-check.txt.

param([switch]$Strict, [Parameter(ValueFromRemainingArguments)][string[]]$Targets)

Set-Location (Join-Path $PSScriptRoot "..")
$summary = "target\target-check.txt"
$results = @()
$failed = 0
if (-not $Targets) {
    $Targets = @("aarch64-linux-android", "x86_64-linux-android", "aarch64-apple-ios", "aarch64-apple-ios-sim", "aarch64-unknown-linux-gnu")
}

function Record($status, $name) {
    $script:results += "$status  $name"
    if ($status -eq "FAIL" -or ($status -eq "SKIP" -and $Strict)) { $script:failed = 1 }
}

function EnvName($prefix, $target) { "$($prefix)_$($target -replace '-', '_')" }

function IsSet($name) { [bool][Environment]::GetEnvironmentVariable($name) }

# Sets CC/CXX/AR for an Android target from the NDK (API 29, the Vulkan 1.1
# floor), unless already set.
function AndroidToolchain($target) {
    $cc = EnvName "CC" $target
    if (IsSet $cc) { return $true }
    $ndk = if ($env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME } else { $env:ANDROID_NDK_ROOT }
    if (-not $ndk) { return $false }
    $bin = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"
    $clang = Join-Path $bin "$($target)29-clang.cmd"
    if (-not (Test-Path $clang)) { return $false }
    [Environment]::SetEnvironmentVariable($cc, $clang)
    [Environment]::SetEnvironmentVariable((EnvName "CXX" $target), (Join-Path $bin "$($target)29-clang++.cmd"))
    [Environment]::SetEnvironmentVariable((EnvName "AR" $target), (Join-Path $bin "llvm-ar.exe"))
    return $true
}

function FeaturesOf($target) {
    cargo tree -p axcenity-player --locked --target $target -e features --prefix none 2> $null
}

Write-Host "==> features: Android builds winit's NativeActivity"
if (FeaturesOf "aarch64-linux-android" | Select-String -SimpleMatch 'android-activity feature "native-activity"') {
    Record "PASS" "features: Android NativeActivity"
} else {
    Record "FAIL" "features: Android NativeActivity (winit's android-native-activity is off)"
}

foreach ($phone in @("aarch64-apple-ios", "aarch64-linux-android")) {
    $os = if ($phone -like "*-ios") { "iOS" } else { "Android" }
    Write-Host "==> features: $os builds have no Luau code generator"
    $tree = FeaturesOf $phone
    if (-not $tree) {
        Record "FAIL" "features: $os without luau-jit (cargo tree failed)"
    } elseif ($tree | Select-String -Pattern '^mlua feature "luau-jit"|^mlua-sys feature "luau-codegen"') {
        Record "FAIL" "features: $os without luau-jit (the code generator is built)"
    } else {
        Record "PASS" "features: $os without luau-jit"
    }
}

$installed = rustup target list --installed
foreach ($target in $Targets) {
    $name = "check $target"
    if ($installed -notcontains $target) {
        Record "SKIP" "$name (run: rustup target add $target)"
        continue
    }
    if ($target -like "*-linux-android") {
        if (-not (AndroidToolchain $target)) { Record "SKIP" "$name (install the Android NDK and set ANDROID_NDK_HOME)"; continue }
    } elseif ($target -like "*-apple-ios*") {
        if (-not (IsSet (EnvName "CC" $target))) { Record "SKIP" "$name (needs Xcode on a Mac)"; continue }
    } elseif ($target -eq "aarch64-unknown-linux-gnu") {
        if (-not (IsSet (EnvName "CC" $target))) { Record "SKIP" "$name (needs an ARM64 Linux C compiler)"; continue }
    }
    # No dedicated server on iOS; phone apps also have the phone host.
    $packages = if ($target -like "*-apple-ios*") { @("-p", "axcenity-player", "-p", "axcenity-player-mobile") }
        elseif ($target -like "*-linux-android") { @("-p", "axcenity-player", "-p", "axcenity-server", "-p", "axcenity-player-mobile") }
        else { @("-p", "axcenity-player", "-p", "axcenity-server") }
    Write-Host ""
    Write-Host "==> $name"
    $global:LASTEXITCODE = 0
    cargo check --locked --target $target @packages
    if ($LASTEXITCODE -eq 0) { Record "PASS" $name } else { Record "FAIL" $name }
}

New-Item -ItemType Directory -Force target | Out-Null
$commit = git rev-parse --short HEAD
$lines = @("Target check on Windows, commit $commit, $(Get-Date)") + $results
$lines | Tee-Object -FilePath $summary
exit $failed
