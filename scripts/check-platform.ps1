# Checks this Windows computer without GitHub: what CI runs, plus the game
# test runner on an example and the dedicated server. macOS and Linux:
# scripts/check-platform.sh. See docs/development.md ("Checking another
# platform").
#
#   powershell -ExecutionPolicy Bypass -File scripts\check-platform.ps1
#
# Every step runs even if one fails. The summary is printed at the end and
# saved to target\platform-check-windows.txt; the exit code is 1 if any failed.

Set-Location (Join-Path $PSScriptRoot "..")
# GPU tests fail instead of skipping when they find no graphics adapter
# (EA08-3). On a machine with no GPU, run with AXCENITY_REQUIRE_GPU=0.
if (-not $env:AXCENITY_REQUIRE_GPU) { $env:AXCENITY_REQUIRE_GPU = "1" }
$summary = "target\platform-check-windows.txt"
$results = @()
$failed = 0

function Step($name, [scriptblock]$run) {
    Write-Host ""
    Write-Host "==> $name"
    $global:LASTEXITCODE = 0
    $script:skip = $false
    & $run
    if ($script:skip) {
        $script:results += "SKIP  $name"
    } elseif ($LASTEXITCODE -eq 0) {
        $script:results += "PASS  $name"
    } else {
        $script:results += "FAIL  $name"
        $script:failed = 1
    }
}

Step "Format" { cargo fmt --all --check }
Step "Workspace hack" {
    cargo hakari --version *> $null
    if ($LASTEXITCODE -eq 0) {
        cargo hakari generate --diff
        if ($LASTEXITCODE -eq 0) { cargo hakari manage-deps --dry-run }
    } else {
        Write-Host "(cargo-hakari isn't installed: skipped; cargo install cargo-hakari --locked)"
        $script:skip = $true
        $global:LASTEXITCODE = 0
    }
}
Step "Build" { cargo build --workspace --all-targets --locked }
# The crates the player must not link: scripts\player-forbidden-deps.txt,
# shared with check-platform.sh and ci.yml.
Step "The player has no editor code" {
    $names = Get-Content scripts\player-forbidden-deps.txt | Where-Object { $_ -and -not $_.StartsWith('#') }
    $pattern = '^(' + ($names -join '|') + ') '
    $tree = cargo tree -p axcenity-player -e normal --prefix none --locked
    $editor = $tree | Select-String -CaseSensitive -Pattern $pattern
    if ($editor) { $editor; $global:LASTEXITCODE = 1 }
}
# Forbidden edges, transitively, and crates.md against the manifests.
Step "Crate rules (crates.md, forbidden edges)" { python scripts\check-crates.py }
Step "Clippy" { cargo clippy --workspace --all-targets --locked -- -D warnings }
Step "Every test" {
    cargo nextest --version *> $null
    if ($LASTEXITCODE -eq 0) {
        cargo nextest run --workspace --locked
    } else {
        Write-Host "(cargo-nextest isn't installed: using cargo test)"
        cargo test --workspace --locked --no-fail-fast
    }
}
# The tests with a time budget, alone and held to it (.config/nextest.toml,
# profile `timing`). Local only: ci.yml leaves it out, since shared runners
# can't keep a frame budget.
Step "Time budgets, one test at a time" {
    cargo nextest --version *> $null
    if ($LASTEXITCODE -eq 0) {
        cargo nextest run --workspace --locked --profile timing
    } else {
        Write-Host "(cargo-nextest isn't installed: skipped)"
        $script:skip = $true
        $global:LASTEXITCODE = 0
    }
}
Step "Doc tests" { cargo test --workspace --doc --locked }
Step "axcenity-test crates/samples/projects/character" {
    cargo run -p axcenity-testing --locked -- crates/samples/projects/character
}
Step "axcenity-server headless" { cargo test -p axcenity-server --test headless --locked }

New-Item -ItemType Directory -Force target | Out-Null
$commit = git rev-parse --short HEAD
$lines = @("Platform check on Windows $([Environment]::OSVersion.Version), commit $commit, $(Get-Date)", "GPU tests required: AXCENITY_REQUIRE_GPU=$env:AXCENITY_REQUIRE_GPU") + $results
$lines | Tee-Object -FilePath $summary
Write-Host "Saved to $summary"
exit $failed
