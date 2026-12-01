$ErrorActionPreference='Stop'
$labRoot=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$baseline=Get-Content -LiteralPath (Join-Path $labRoot '.lab-runtime\original-baseline.json') -Raw|ConvertFrom-Json
$currentHead=(git -C $baseline.root rev-parse HEAD)
$currentStatus=(git -C $baseline.root status --porcelain|Out-String).Trim()
if($currentHead -ne $baseline.head -or $currentStatus -ne $baseline.status){throw 'Original source state changed since baseline.'}
if((Get-FileHash -LiteralPath (Join-Path $baseline.root '.env')).Hash -ne $baseline.envHash){throw 'Original .env changed since baseline.'}
if($baseline.codexConfig -and (Get-FileHash -LiteralPath $baseline.codexConfig).Hash -ne $baseline.codexHash){throw 'Global Codex configuration changed since baseline.'}
Write-Host 'Verified: original source, original .env and global Codex configuration are unchanged.'
