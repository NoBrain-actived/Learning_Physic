$ErrorActionPreference = 'Stop'
$application = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\target\release\physics-studio-rust.exe'))
$instances = @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -eq $application })
foreach ($instance in $instances) {
    Write-Host "Stopping Physics Studio process tree: $($instance.ProcessId)"
    & taskkill.exe /PID $instance.ProcessId /T /F
    if ($LASTEXITCODE -ne 0 -and (Get-Process -Id $instance.ProcessId -ErrorAction SilentlyContinue)) {
        throw "Could not stop Physics Studio PID $($instance.ProcessId)."
    }
}
if (-not $instances) { Write-Host 'No running Physics Studio instance from this project.' }
