$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
cargo test --locked
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --locked --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
python scripts/package.py
if ($LASTEXITCODE) { exit $LASTEXITCODE }
