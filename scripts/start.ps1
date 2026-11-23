$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

npm --prefix web install
npm --prefix web run build
cargo run --release

