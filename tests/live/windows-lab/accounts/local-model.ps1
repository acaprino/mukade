# Dedicated Windows QA lab only. Download public binaries and weights, verify before use.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Lab,[ValidateSet('smol','qwen')][string]$Model='smol',[int]$Port=19741,[switch]$PrepareOnly,[string]$MukadeDir,[string]$ConnectorExe,[ValidatePattern('^conn-[a-zA-Z0-9_-]+$')][string]$CheckRun)
$ErrorActionPreference='Stop'
$base=(Resolve-Path $Lab).Path
$appDir=if($MukadeDir){(Resolve-Path -LiteralPath $MukadeDir).Path}else{Join-Path $base 'Mukade'}
$dir=Join-Path $base 'local-model'
if(!(Test-Path -LiteralPath (Join-Path $appDir 'mukade.exe'))){throw 'Wrong lab or MukadeDir'}
if($Port -lt 1024 -or $Port -gt 65535){throw 'Use an unprivileged port'}
New-Item $dir -ItemType Directory -Force | Out-Null
function Get-VerifiedResource([string]$Name,[string]$URL,[string]$Hash) {
    $out=Join-Path $dir $Name
    if(!(Test-Path -LiteralPath $out)){
        curl.exe --proto '=https' --proto-redir '=https' -fLsS --retry 2 --connect-timeout 20 --max-time 480 -o "$out.download" $URL
        if($LASTEXITCODE){throw "Download failed for $Name"}
        if((Get-FileHash "$out.download").Hash -ne $Hash){throw "Hash mismatch for $Name"}
        Move-Item "$out.download" $out
    }
    if((Get-FileHash $out).Hash -ne $Hash){throw "Hash mismatch for $Name"}
    Write-Host "Verified $Name"
    return $out
}
$archive=Get-VerifiedResource 'llama-b13735.zip' 'https://github.com/ggml-org/llama.cpp/releases/download/b13735/llama-b13735-bin-win-cpu-x64.zip' '00c6c040dd4937e81dd1a0c9960a2e7c26d6b72eb80c0c69d4c42e1f679c21fc'
if($Model -eq 'smol'){
    $weights=Get-VerifiedResource 'smol.gguf' 'https://huggingface.co/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/09816acd5d99df7be770d85ea30822623dab342c/SmolLM2-135M-Instruct-Q4_K_M.gguf' '2e8040ceae7815abe0dcb3540b9995eaa1fa0d2ca9e797d0a635ae4433c68c2d'
}else{
    $weights=Get-VerifiedResource 'qwen.gguf' 'https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/9217f5db79a29953eb74d5343926648285ec7e67/qwen2.5-0.5b-instruct-q4_k_m.gguf' '74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db'
}
if($PrepareOnly){return}
if ([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $Port }) {
    throw "Port $Port is busy. Select another port."
}
$bin=Join-Path $dir ([guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $archive -DestinationPath $bin
$exe=Get-ChildItem $bin -Recurse -Filter llama-server.exe|Select-Object -First 1
if(!$exe){throw 'Missing llama-server'}
$opts=@('--host','127.0.0.1','--port',"$Port",'-m',"$Model.gguf",'--alias',"lab-$Model",'-c','4096','-np','1','-t','3','--no-webui','--temp','0','--seed','41')
if(!$CheckRun) {
    Push-Location $dir
    try { & $exe.FullName @opts } finally { Pop-Location }
    return
}
if(Test-Path "$base\runs\$CheckRun"){throw 'Choose a new CheckRun'}
$worker=Start-Process $exe.FullName -ArgumentList $opts -WorkingDirectory $dir -WindowStyle Hidden -PassThru -RedirectStandardError "$bin\server.log" -RedirectStandardOutput "$bin\server.out"
try {
    for ($i=0;$i -lt 100;$i++){
        Start-Sleep -Milliseconds 500
        if($worker.HasExited){throw "llama-server stopped. See $bin\server.log"}
        $health = curl.exe --noproxy '*' -sf --max-time 2 "http://127.0.0.1:$Port/health"
        if($LASTEXITCODE -eq 0 -and $health -match '"ok"'){break}
    }
    if($worker.HasExited -or !$health -or $health -notmatch '"ok"'){throw 'Local server not ready'}
    $names = curl.exe --noproxy '*' -sf --max-time 3 "http://127.0.0.1:$Port/v1/models" | ConvertFrom-Json
    if($LASTEXITCODE -ne 0 -or $worker.HasExited -or $names.data[0].id -ne "lab-$Model"){throw 'Unexpected model or process on test port'}
    $flags=@('--lab',$base,'--run',$CheckRun,'--port',"$Port",'--only','pi')
    if($MukadeDir){$flags+=@('--mukade-dir',$appDir)}
    if($ConnectorExe){$flags+=@('--connector-exe',(Resolve-Path -LiteralPath $ConnectorExe).Path)}
    node.exe "$PSScriptRoot\local-inference.mjs" @flags
    if($LASTEXITCODE){throw 'Local inference checks failed'}
} finally {
    if(!$worker.HasExited){$worker.Kill(); $worker.WaitForExit()}
}
