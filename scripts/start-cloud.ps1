param([switch]$BuildOnly)

$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

npm --prefix render ci
if ($LASTEXITCODE -ne 0) { throw "Video renderer dependency install failed ($LASTEXITCODE)." }

npm --prefix web install
if ($LASTEXITCODE -ne 0) { throw "npm install thất bại ($LASTEXITCODE)." }
npm --prefix web run build
if ($LASTEXITCODE -ne 0) { throw "Frontend build thất bại ($LASTEXITCODE)." }
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Rust build thất bại ($LASTEXITCODE)." }

if (-not $BuildOnly) {
    & (Join-Path $PSScriptRoot '..\target\release\physics-studio-rust.exe')
    if ($LASTEXITCODE -ne 0) { throw "Physics Studio dừng với mã $LASTEXITCODE." }
}
