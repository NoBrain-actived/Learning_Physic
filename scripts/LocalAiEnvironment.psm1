function Invoke-WithTemporaryEnvironment {
    param(
        [Parameter(Mandatory)][hashtable]$Variables,
        [Parameter(Mandatory)][scriptblock]$Action
    )

    $saved = @{}
    foreach ($name in $Variables.Keys) {
        $path = "Env:$name"
        $saved[$name] = @{
            Exists = Test-Path $path
            Value = [Environment]::GetEnvironmentVariable($name, 'Process')
        }
        [Environment]::SetEnvironmentVariable($name, [string]$Variables[$name], 'Process')
    }
    try {
        & $Action
    } finally {
        foreach ($name in $Variables.Keys) {
            if ($saved[$name].Exists) {
                [Environment]::SetEnvironmentVariable($name, [string]$saved[$name].Value, 'Process')
            } else {
                Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
            }
        }
    }
}

Export-ModuleMember -Function Invoke-WithTemporaryEnvironment
