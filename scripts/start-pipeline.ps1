param([switch]$SkipBuild,[int]$Port=3001)
$ErrorActionPreference='Stop'
Import-Module (Join-Path $PSScriptRoot 'ProcessLifecycle.psm1') -Force
Assert-PhysicsPortAvailable $Port
if(-not $env:PHYSICS_JOB_MANAGED){Invoke-PhysicsManagedScript -ScriptPath $PSCommandPath -Parameters $PSBoundParameters;return}
$labRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
Set-Location -LiteralPath $labRoot
$env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"
if(-not(Test-Path -LiteralPath (Join-Path $labRoot '.env'))){throw 'Missing lab .env. Copy .env.pipeline.example to .env and fill the three slots.'}
# Only this managed child process is changed. Never inherit legacy credentials.
foreach($item in @(Get-ChildItem Env:)){
 if($item.Name -match '^(AI_|LOCAL_AI_|XINGCHI_|ANALYZE_|GENERATE_|REVIEW_)'){
  Remove-Item -LiteralPath ("Env:"+$item.Name)
 }
}
foreach($line in Get-Content -LiteralPath (Join-Path $labRoot '.env')){
 if($line -match '^\s*([A-Z_]+)\s*=\s*(.*?)\s*$'){
  [Environment]::SetEnvironmentVariable($Matches[1],$Matches[2].Trim('"',"'"),'Process')
 }
}
if(-not $SkipBuild){
 npm --prefix render ci
 if($LASTEXITCODE -ne 0){throw 'Renderer dependencies failed.'}
 npm --prefix web ci
 if($LASTEXITCODE -ne 0){throw 'Frontend dependencies failed.'}
 npm --prefix web run build
 if($LASTEXITCODE -ne 0){throw 'Frontend build failed.'}
 cargo build --release --target-dir (Join-Path $labRoot 'target')
 if($LASTEXITCODE -ne 0){throw 'Rust build failed.'}
}
if(-not(Test-Path -LiteralPath (Join-Path $labRoot 'tools\cline-runtime\node_modules\cline\bin\cline'))){
 npm --prefix tools/cline-runtime ci
 if($LASTEXITCODE -ne 0){throw 'Local Cline dependency install failed.'}
}
$env:PORT=[string]$Port
$env:STATIC_ROOT=Join-Path $labRoot 'web\dist'
Write-Host "Physics Studio - three API slots: http://127.0.0.1:$Port"
Write-Host 'Configuration: lab .env. Unfilled slots stay unavailable; backups are never loaded.'
& (Join-Path $labRoot 'target\release\physics-studio-rust.exe')
if($LASTEXITCODE -ne 0){throw "Physics Studio exited with code $LASTEXITCODE."}
