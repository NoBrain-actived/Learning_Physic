param(
    [string]$IContentRoot = $(if ($env:ICONTENT_ROOT) { $env:ICONTENT_ROOT } else { 'D:\Youtube\Tools\iContent-0.6.1\iContent' }),
    [int]$AiPort = 11435,
    [int]$AppPort = 3001,
    [switch]$ValidateOnly,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'ProcessLifecycle.psm1') -Force
if ($AppPort -eq $AiPort) { throw 'AppPort and AiPort must be different.' }
Assert-PhysicsPortAvailable $AppPort
Assert-PhysicsPortAvailable $AiPort
if (-not $env:PHYSICS_JOB_MANAGED) {
    Invoke-PhysicsManagedScript -ScriptPath $PSCommandPath -Parameters $PSBoundParameters
    return
}
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Import-Module (Join-Path $PSScriptRoot 'LocalAiEnvironment.psm1') -Force

$server = Join-Path $IContentRoot 'ai\engines\llama-b12223\llama-server.exe'
$model = Join-Path $IContentRoot 'ai\models\Qwen3-4B-Q4_K_M.gguf'

if (-not (Test-Path -LiteralPath $server -PathType Leaf)) {
    throw "Không tìm thấy llama-server của iContent: $server`nHãy cài gói Dịch offline trong iContent hoặc đặt ICONTENT_ROOT đúng thư mục."
}
if (-not (Test-Path -LiteralPath $model -PathType Leaf)) {
    throw "Không tìm thấy Qwen3 4B của iContent: $model`nHãy cài gói Vẽ ảnh offline trong iContent."
}

function Test-LocalPort([int]$Port) {
    $client = [System.Net.Sockets.TcpClient]::new()
    try {
        $task = $client.ConnectAsync('127.0.0.1', $Port)
        return $task.Wait(250) -and $client.Connected
    } catch {
        return $false
    } finally {
        $client.Dispose()
    }
}

if (Test-LocalPort $AiPort) {
    throw "Cổng local AI $AiPort đang được tiến trình khác sử dụng. Hãy đóng tiến trình đó hoặc chạy .\scripts\start.ps1 -AiPort <cổng-khác>."
}
if ($ValidateOnly) {
    Write-Host "Cấu hình local AI hợp lệ: Qwen3 4B · cổng $AiPort"
    exit 0
}

if (-not $SkipBuild) {
    npm --prefix render ci
    if ($LASTEXITCODE -ne 0) { throw "Video renderer dependency install failed ($LASTEXITCODE)." }
    npm --prefix web install
    if ($LASTEXITCODE -ne 0) { throw "npm install thất bại ($LASTEXITCODE)." }
    npm --prefix web run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend build thất bại ($LASTEXITCODE)." }
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Rust build thất bại ($LASTEXITCODE)." }
}

$logDir = Join-Path $PSScriptRoot '..\logs'
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$stdoutLog = Join-Path $logDir 'qwen-local.stdout.log'
$stderrLog = Join-Path $logDir 'qwen-local.stderr.log'
$llama = $null

try {
    Write-Host "Đang nạp Qwen3 4B từ iContent (lần đầu có thể mất 20–40 giây)..."
    $quotedModel = '"' + $model + '"'
    $llamaArgs = @('-m', $quotedModel, '--host', '127.0.0.1', '--port', "$AiPort", '-c', '8192', '-np', '1', '--no-webui', '--cors-origins', 'localhost')
    $llama = Start-Process -FilePath $server -ArgumentList $llamaArgs -WorkingDirectory (Split-Path $server) `
        -WindowStyle Hidden -RedirectStandardOutput $stdoutLog -RedirectStandardError $stderrLog -PassThru

    $deadline = [DateTime]::UtcNow.AddMinutes(3)
    $ready = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($llama.HasExited) {
            $tail = if (Test-Path $stderrLog) { (Get-Content $stderrLog -Tail 12) -join "`n" } else { '' }
            throw "Qwen local dừng khi khởi động.`n$tail"
        }
        try {
            $health = Invoke-RestMethod -Uri "http://127.0.0.1:$AiPort/health" -TimeoutSec 2
            if ($health.status -eq 'ok') { $ready = $true; break }
        } catch {
            Start-Sleep -Milliseconds 400
        }
    }
    if (-not $ready) { throw 'Qwen local khởi động quá 3 phút. Xem logs\qwen-local.stderr.log.' }

    Write-Host "Qwen3 4B sẵn sàng tại http://127.0.0.1:$AiPort"
    Write-Host "Physics Studio: http://127.0.0.1:$AppPort"
    Invoke-WithTemporaryEnvironment -Variables @{
        LOCAL_AI_API_KEY = 'local'
        LOCAL_AI_BASE_URL = "http://127.0.0.1:$AiPort/v1"
        LOCAL_AI_MODEL = 'Qwen3-4B-Q4_K_M'
        LOCAL_AI_TIMEOUT_SECONDS = '600'
        LOCAL_AI_STRICT_JSON_SCHEMA = 'true'
        LOCAL_AI_REDACT_API_KEY = 'false'
        PORT = "$AppPort"
    } -Action {
        & (Join-Path $PSScriptRoot '..\target\release\physics-studio-rust.exe')
        if ($LASTEXITCODE -ne 0) { throw "Physics Studio dừng với mã $LASTEXITCODE." }
    }
} finally {
    if ($null -ne $llama -and -not $llama.HasExited) {
        Stop-Process -Id $llama.Id -Force
        $llama.WaitForExit()
    }
}

