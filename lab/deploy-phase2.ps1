$ErrorActionPreference = 'Stop'
$lab = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$staged = Join-Path $lab '.lab-runtime\build-phase2\release\physics-studio-rust.exe'
$target = Join-Path $lab 'target\release\physics-studio-rust.exe'
$backup = Join-Path $lab ('.lab-runtime\phase2-before-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.exe')
foreach ($path in @($staged, $target, $backup)) {
    if (-not [IO.Path]::GetFullPath($path).StartsWith($lab + '\', [StringComparison]::OrdinalIgnoreCase)) { throw 'Path outside lab' }
}
if (-not (Test-Path -LiteralPath $staged)) { throw 'Build Phase2 first' }
$listener = Get-NetTCPConnection -LocalPort 3001 -State Listen -ErrorAction SilentlyContinue
if ($listener) {
    $owned = Get-CimInstance Win32_Process -Filter ("ProcessId=" + $listener.OwningProcess)
    if ($owned.ExecutablePath -ne $target) { throw 'Port3001 belongs to another application; no process was stopped' }
}
if (Test-Path -LiteralPath $target) { Move-Item -LiteralPath $target -Destination $backup }
Copy-Item -LiteralPath $staged -Destination $target
if ((Get-FileHash -LiteralPath $staged).Hash -ne (Get-FileHash -LiteralPath $target).Hash) { throw 'Binary hash mismatch' }
if ($listener) { Stop-Process -Id $listener.OwningProcess -Force }
for ($i = 0; $i -lt 50; $i++) {
    if (-not (Get-NetTCPConnection -LocalPort 3001 -State Listen -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 100
}
$managedBackup = $env:PHYSICS_JOB_MANAGED
try {
    Remove-Item Env:PHYSICS_JOB_MANAGED -ErrorAction SilentlyContinue
    Start-Process powershell.exe -WindowStyle Hidden -WorkingDirectory $lab -ArgumentList @('-NoProfile', '-NoExit', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $lab 'scripts\start-pipeline.ps1'), '-SkipBuild', '-Port', '3001') | Out-Null
} finally {
    if ($null -ne $managedBackup) { $env:PHYSICS_JOB_MANAGED = $managedBackup }
}
Write-Output 'Published Phase2 binary and started managed launcher on3001'
