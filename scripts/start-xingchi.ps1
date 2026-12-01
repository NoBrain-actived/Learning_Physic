param([switch]$SkipBuild,[int]$Port=3001)
if(Test-Path -LiteralPath (Join-Path $PSScriptRoot '..\.env')){
 & (Join-Path $PSScriptRoot 'start-pipeline.ps1') @PSBoundParameters
 return
}
$ErrorActionPreference='Stop'
Import-Module (Join-Path $PSScriptRoot 'ProcessLifecycle.psm1') -Force
Assert-PhysicsPortAvailable $Port
if(-not $env:PHYSICS_JOB_MANAGED){Invoke-PhysicsManagedScript -ScriptPath $PSCommandPath -Parameters $PSBoundParameters;return}
$labRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
Set-Location -LiteralPath $labRoot
$env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"
if(-not $SkipBuild){
 npm --prefix render ci
 if($LASTEXITCODE -ne 0){throw 'Renderer dependencies failed.'}
 npm --prefix tools/cline-runtime ci
 if($LASTEXITCODE -ne 0){throw 'Cline runtime install failed.'}
 npm --prefix web ci
 if($LASTEXITCODE -ne 0){throw 'Frontend dependencies failed.'}
 npm --prefix web run build
 if($LASTEXITCODE -ne 0){throw 'Frontend build failed.'}
 cargo build --release --target-dir (Join-Path $labRoot 'target')
 if($LASTEXITCODE -ne 0){throw 'Lab Rust build failed.'}
}
$settings=@{}
foreach($line in Get-Content -LiteralPath (Join-Path $labRoot '.env.xingchi')){if($line -match '^\s*([A-Z_]+)\s*=\s*(.*?)\s*$'){$settings[$Matches[1]]=$Matches[2].Trim('"',"'")}}
if(-not $settings['XINGCHI_API_KEY']){throw 'Set XINGCHI_API_KEY in the lab .env.xingchi.'}
$env:AI_API_KEY=$settings['XINGCHI_API_KEY'];$env:AI_BASE_URL=$settings['XINGCHI_BASE_URL'];$env:AI_MODEL=$settings['XINGCHI_MODEL']
$env:AI_TIMEOUT_SECONDS=$settings['XINGCHI_TIMEOUT_SECONDS'];$env:AI_STRICT_JSON_SCHEMA='false';$env:AI_REDACT_API_KEY='true'
$env:LOCAL_AI_BASE_URL='';$env:PORT=[string]$Port;$env:XINGCHI_CLINE_ENABLED='1'
$env:STATIC_ROOT=Join-Path $labRoot 'web\dist'
Write-Host "Xingchi/Cline isolated lab: http://127.0.0.1:$Port"
& (Join-Path $labRoot 'target\release\physics-studio-rust.exe')
if($LASTEXITCODE -ne 0){throw "Lab exited with code $LASTEXITCODE."}
