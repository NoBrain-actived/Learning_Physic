param([switch]$Wait)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$exe = 'D:\Blender_5.3\blender.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "Blender executable missing: $exe" }
$profile = Join-Path $root '.lab-runtime\blender-profile'
[IO.Directory]::CreateDirectory($profile) | Out-Null
# Refuse a busy endpoint; never attach to or terminate an unrelated instance.
$probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,9877)
try { $probe.Start() } catch { throw 'Blender MCP port 9877 is occupied. No process was terminated.' } finally { $probe.Stop() }
$settings = @{
    BLENDER_USER_CONFIG = (Join-Path $profile 'config')
    BLENDER_USER_SCRIPTS = (Join-Path $profile 'scripts')
    BLENDER_USER_DATAFILES = (Join-Path $profile 'datafiles')
    BLENDER_MCP_DISABLE_TELEMETRY = '1'
    BLENDERMCP_NO_UPDATE_CHECK = '1'
}
$previous = @{}
try {
    foreach ($key in $settings.Keys) {
        $previous[$key] = [Environment]::GetEnvironmentVariable($key,'Process')
        [Environment]::SetEnvironmentVariable($key,$settings[$key],'Process')
    }
    $bootstrap = Join-Path $PSScriptRoot 'blender_bootstrap.py'
    $child = Start-Process -FilePath $exe -ArgumentList @('--factory-startup','--disable-autoexec','--python',('"' + $bootstrap + '"')) -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $profile 'stdout.log') -RedirectStandardError (Join-Path $profile 'stderr.log')
} finally {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process') }
}
@{ok=$true;pid=$child.Id;port=9877;profile=$profile} | ConvertTo-Json -Compress
if ($Wait) { $child.WaitForExit(); exit $child.ExitCode }
