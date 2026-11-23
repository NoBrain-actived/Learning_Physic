$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\scripts\LocalAiEnvironment.psm1') -Force

$env:AI_API_KEY = 'cloud-secret'
Remove-Item Env:AI_STRICT_JSON_SCHEMA -ErrorAction SilentlyContinue

try {
    Invoke-WithTemporaryEnvironment -Variables @{
        AI_API_KEY = 'local'
        AI_STRICT_JSON_SCHEMA = 'true'
    } -Action {
        if ($env:AI_API_KEY -ne 'local' -or $env:AI_STRICT_JSON_SCHEMA -ne 'true') {
            throw 'Local values were not visible inside the action.'
        }
        throw 'expected action failure'
    }
} catch {
    if ($_.Exception.Message -ne 'expected action failure') { throw }
}

if ($env:AI_API_KEY -ne 'cloud-secret') { throw 'Existing cloud key was not restored.' }
if (Test-Path Env:AI_STRICT_JSON_SCHEMA) { throw 'Previously absent environment variable was not removed.' }
Write-Output 'temporary environment restored'
