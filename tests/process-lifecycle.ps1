param([switch]$Owner, [string]$ReadyFile)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
Import-Module (Join-Path $repo 'scripts\ProcessLifecycle.psm1') -Force
$fixture = Join-Path $PSScriptRoot 'fixtures\process-tree.cjs'
$node = (Get-Command node.exe).Source
function Wait-Ready([string]$Path) {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    while ([DateTime]::UtcNow -lt $deadline) {
        if (Test-Path -LiteralPath $Path) { try { return (Get-Content -Raw -LiteralPath $Path | ConvertFrom-Json) } catch {} }
        Start-Sleep -Milliseconds 100
    }
    throw 'Fixture did not become ready'
}
function Assert-Disposed($Tree) {
    $deadline = [DateTime]::UtcNow.AddSeconds(8)
    do {
        $remaining = @($Tree.parent,$Tree.child) | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
        if (-not $remaining) { Assert-PhysicsPortAvailable $Tree.port; return }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Owned processes survived: $remaining"
}
if ($Owner) {
    $job = [PhysicsProcessJob]::new()
    try {
        $child = $job.Start($node,([PhysicsProcessJob]::Quote($fixture)+' '+[PhysicsProcessJob]::Quote($ReadyFile)),$repo)
        while (-not $child.HasExited) { Start-Sleep -Milliseconds 200 }
    } finally { $job.Dispose() }
    return
}
$temp = Join-Path ([IO.Path]::GetTempPath()) ('physics-job-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$listener.Start()
$unrelatedPort = $listener.LocalEndpoint.Port
try {
    $blocked = $false
    try { Assert-PhysicsPortAvailable $unrelatedPort } catch { $blocked = $true }
    if (-not $blocked) { throw 'Occupied port was not rejected' }
    $ready = Join-Path $temp 'normal.json'
    $job = [PhysicsProcessJob]::new()
    try {
        $child = $job.Start($node,([PhysicsProcessJob]::Quote($fixture)+' '+[PhysicsProcessJob]::Quote($ready)),$repo)
        $tree = Wait-Ready $ready
    } finally { $job.Dispose() }
    Assert-Disposed $tree
    Write-Host 'PASS: dispose kills child/grandchild and releases owned port'

    $ready = Join-Path $temp 'forced.json'
    $hostExe = (Get-Process -Id $PID).Path
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File '+[PhysicsProcessJob]::Quote($PSCommandPath)+' -Owner -ReadyFile '+[PhysicsProcessJob]::Quote($ready)
    $ownerProcess = Start-Process -FilePath $hostExe -ArgumentList $arguments -WindowStyle Hidden -PassThru
    try { $tree = Wait-Ready $ready } finally { if (-not $ownerProcess.HasExited) { Stop-Process -Id $ownerProcess.Id -Force } }
    Assert-Disposed $tree
    Write-Host 'PASS: force-killing owner reaps entire job tree'
    $blocked = $false
    try { Assert-PhysicsPortAvailable $unrelatedPort } catch { $blocked = $true }
    if (-not $blocked) { throw 'Unrelated listener was terminated' }
    Write-Host 'PASS: unrelated listener remains alive'
} finally { $listener.Stop() }
