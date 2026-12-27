# Run inside an empty Windows x64 test VM. Installation only, no paid requests.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Lab,
    [switch]$DesktopClients,
    [switch]$CoreOnly
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Requires Windows x64' }
if (Test-Path -LiteralPath $Lab) { throw 'Choose a new directory outside any checkout' }
if ($CoreOnly -and $DesktopClients) { throw 'Choose either CoreOnly or DesktopClients' }
if (!$CoreOnly) { Get-Command uv.exe -ErrorAction Stop | Out-Null }
foreach ($name in 'node.exe','npm.cmd','git.exe','curl.exe','tar.exe') {
    Get-Command $name -ErrorAction Stop | Out-Null
}
if (([int](& node.exe -p 'parseInt(process.versions.node)')) -lt 24) { throw 'Use Node 24 or later' }
function Invoke-Checked([string]$Tool, [string[]]$Arguments) {
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool failed ($LASTEXITCODE)" }
}
function Get-Verified([string]$Url,[string]$File,[string]$Digest) {
    Invoke-Checked curl.exe @('-fsSL','--retry','2','-o',$File,$Url)
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Digest) { throw "Unexpected SHA256 for $File" }
}
function Test-Publisher([string]$File,[string]$Publisher) {
    $s = Get-AuthenticodeSignature -LiteralPath $File
    if ($s.Status -ne 'Valid' -or !$s.SignerCertificate.Subject.StartsWith("CN=$Publisher,")) {
        throw "Unexpected signature for $File"
    }
}
$Lab = (New-Item -ItemType Directory -Path $Lab).FullName
Push-Location -LiteralPath $Lab
$oldCache = $env:UV_CACHE_DIR
$oldPython = $env:UV_PYTHON_INSTALL_DIR
$oldEnv = $env:UV_PROJECT_ENVIRONMENT
$oldKey = $env:OPENROUTER_API_KEY
try {
    $env:OPENROUTER_API_KEY = $null
    $env:UV_CACHE_DIR = "$Lab\uv-cache"
    $env:UV_PYTHON_INSTALL_DIR = "$Lab\python"
    $env:UV_PROJECT_ENVIRONMENT = "$Lab\hvenv"
    Get-Verified 'https://github.com/acaprino/mukade/releases/download/v0.1.23/Mukade-0.1.23-windows-x64.zip' 'mukade.zip' '8E1CB950CD08FF8B2AAACC6CA6BBA7F5DB4615DE42F4F01F82BB160C74DEBDCE'
    Invoke-Checked tar.exe @('-xf','mukade.zip')
    Invoke-Checked "$Lab\Mukade\mukade.exe" @('--version')
    Get-Verified 'https://codeload.github.com/acaprino/mukade/zip/7249dd0594d97bd30146d76cbcce0d8a3f413940' 'repo.zip' '6DDD04C5A71FBAD9CF415AEBE226EDDEC0A4571124983189FA1C89B313647063'
    New-Item -Type Directory src | Out-Null
    Invoke-Checked tar.exe @('-xf','repo.zip','--strip-components','1','-C','src')
    $packages = [ordered]@{
        claude_code = '@anthropic-ai/claude-code@2.1.332'
        codex = '@openai/codex@0.172.0'
        opencode = '@opencode/cli@2.4.2'
        pi = '@earendil-works/pi-coding-agent@1.7.0'
    }
    if (!$CoreOnly) { $packages.deepseek_harness = '@deepseek-ai/dsh@0.2.2-rc.5' }
    foreach ($id in $packages.Keys) {
        $params = @('install','--prefix',"$Lab\$id",'--no-audit','--no-fund',$packages[$id])
        if ($id -eq 'pi') { $params += '--ignore-scripts' }
        Invoke-Checked npm.cmd $params
    }
    if (!$CoreOnly) {
        Invoke-Checked npm.cmd @('install','--prefix',"$Lab\tools",'pnpm@10.34.9','--ignore-scripts','--no-audit','--no-fund')
        Invoke-Checked git.exe @('clone','--depth','1','--branch','v0.23.5','https://github.com/NousResearch/hermes-agent','hermes')
        Invoke-Checked uv.exe @('sync','--directory','hermes','--frozen','--no-dev','--python','3.14')
        @'
from pathlib import Path
import sys
sys.path.insert(0,"src/tests/live")
from antigravity import install_windows
install_windows(Path.cwd(), {}, "1.6.4")
'@ | Set-Content -Encoding Ascii agy.py
        Invoke-Checked uv.exe @('run','--no-project','--python','3.14','agy.py')
    }
    if ($DesktopClients) {
        Get-Verified 'https://update.code.visualstudio.com/1.151.1/win32-x64-archive/stable' 'code.zip' '4E6AB3D7468EA9C0AEB743C81A38AF44031605BE9E410F62D6F830ED5E46D75A'
        New-Item -Type Directory code | Out-Null
        Invoke-Checked tar.exe @('-xf','code.zip','-C','code')
        Test-Publisher "$Lab\code\Code.exe" 'Microsoft Corporation'
        Invoke-Checked "$Lab\code\bin\code.cmd" @('--user-data-dir',"$Lab\vsdata",'--extensions-dir',"$Lab\extensions",'--install-extension','GitHub.copilot-chat@0.79.0')
        Get-Verified 'https://edgedl.me.gvt1.com/edgedl/release2/j0qc3/antigravity/stable/2.10.0-5643617398816768/windows-x64/Antigravity%20IDE.exe' 'ide.exe' '9E15B8FEBAD544327855A006C91245F95355A3187028A7E3D7982489E5A41E3D'
        Test-Publisher "$Lab\ide.exe" 'Google LLC'
        $params = @('/CURRENTUSER','/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',('/DIR="' + $Lab + '\ide"'),'/TASKS=','/NOICONS','/MERGETASKS=!runcode,!addtopath,!desktopicon,!associatewithfiles')
        $p = Start-Process "$Lab\ide.exe" -ArgumentList $params -Wait -PassThru
        if ($p.ExitCode -ne 0) { throw 'Antigravity IDE installer failed' }
    }
} finally {
    $env:UV_PROJECT_ENVIRONMENT = $oldEnv
    $env:UV_CACHE_DIR = $oldCache
    $env:UV_PYTHON_INSTALL_DIR = $oldPython
    $env:OPENROUTER_API_KEY = $oldKey
    Pop-Location
}
