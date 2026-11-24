if (-not ('PhysicsProcessJob' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'ProcessJob.cs') }
function Get-PhysicsAppPort {
    param([int]$ExplicitPort = 0)
    if ($ExplicitPort -gt 0) { return $ExplicitPort }
    if ($env:PORT -match '^\d+$') { return [int]$env:PORT }
    $envFile = Join-Path $PSScriptRoot '..\.env'
    if (Test-Path -LiteralPath $envFile) {
        foreach ($line in Get-Content -LiteralPath $envFile) {
            if ($line -match '^\s*PORT\s*=\s*["'']?(\d+)["'']?\s*$') { return [int]$Matches[1] }
        }
    }
    return 3000
}
function Assert-PhysicsPortAvailable {
    param([int]$Port)
    if ($Port -lt 1 -or $Port -gt 65535) { throw "Port must be between 1 and 65535: $Port" }
    $probe = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, $Port)
    try { $probe.Start() } catch {
        $owner = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty OwningProcess
        throw "Port $Port is already in use (PID $owner). Stop that instance before starting Physics Studio again. No process was terminated."
    } finally { $probe.Stop() }
}
function Invoke-PhysicsManagedScript {
    param([Parameter(Mandatory)][string]$ScriptPath, [hashtable]$Parameters = @{})
    $job = [PhysicsProcessJob]::new()
    $previous = [Environment]::GetEnvironmentVariable('PHYSICS_JOB_MANAGED','Process')
    try {
        $hostExe = (Get-Process -Id $PID).Path
        $arguments = @('-NoProfile','-ExecutionPolicy','Bypass','-File',[PhysicsProcessJob]::Quote($ScriptPath))
        foreach ($key in $Parameters.Keys) {
            $value = $Parameters[$key]
            if ($value -is [System.Management.Automation.SwitchParameter]) {
                if ($value.IsPresent) { $arguments += "-$key" }
            } else { $arguments += "-$key"; $arguments += [PhysicsProcessJob]::Quote([string]$value) }
        }
        [Environment]::SetEnvironmentVariable('PHYSICS_JOB_MANAGED','1','Process')
        $child = $job.Start($hostExe,($arguments -join ' '),(Split-Path $PSScriptRoot))
        [Environment]::SetEnvironmentVariable('PHYSICS_JOB_MANAGED',$previous,'Process')
        Write-Host 'Physics Studio managed session. Ctrl+C stops this session and all its child processes.'
        while (-not $child.HasExited) { Start-Sleep -Milliseconds 200; $child.Refresh() }
        $child.WaitForExit()
        if ($child.ExitCode -ne 0) { throw "Physics Studio launcher exited with code $($child.ExitCode). See the error above." }
    } finally {
        [Environment]::SetEnvironmentVariable('PHYSICS_JOB_MANAGED',$previous,'Process')
        $job.Dispose()
    }
}
Export-ModuleMember -Function Invoke-PhysicsManagedScript,Assert-PhysicsPortAvailable,Get-PhysicsAppPort
