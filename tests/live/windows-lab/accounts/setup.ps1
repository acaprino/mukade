# Run inside an empty Windows x64 test VM. Installation only, no paid requests.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Lab,
    [switch]$DesktopClients,
    [switch]$CoreOnly,
    [string]$MukadeZip,
    [string]$MukadeSha256,
    [string]$SourceDir
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Requires Windows x64' }
if (Test-Path -LiteralPath $Lab) { throw 'Choose a new directory outside any checkout' }
if ($CoreOnly -and $DesktopClients) { throw 'Choose either CoreOnly or DesktopClients' }
if ($MukadeSha256 -and !$MukadeZip) { throw 'Use -MukadeSha256 with -MukadeZip' }
if ($MukadeZip) {
    $MukadeZip = (Resolve-Path -LiteralPath $MukadeZip).Path
    if ($MukadeSha256 -and (Get-FileHash -LiteralPath $MukadeZip -Algorithm SHA256).Hash -ne $MukadeSha256) {
        throw "Unexpected SHA256 for $MukadeZip"
    }
}
if ($SourceDir) {
    $SourceDir = (Resolve-Path -LiteralPath $SourceDir).Path
    if (!(Test-Path -LiteralPath (Join-Path $SourceDir 'factory\mukade\baseline.py'))) {
        throw 'SourceDir must point to a Mukade repository tree'
    }
}
$catalog = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'lab-harnesses.json') -Raw -Encoding UTF8 | ConvertFrom-Json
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
    if ($MukadeZip) {
        Invoke-Checked tar.exe @('-xf',$MukadeZip)
    } else {
        Get-Verified 'https://github.com/acaprino/mukade/releases/download/v0.1.23/Mukade-0.1.23-windows-x64.zip' 'mukade.zip' '8E1CB950CD08FF8B2AAACC6CA6BBA7F5DB4615DE42F4F01F82BB160C74DEBDCE'
        Invoke-Checked tar.exe @('-xf','mukade.zip')
    }
    Invoke-Checked "$Lab\Mukade\mukade.exe" @('--version')
    New-Item -Type Directory src | Out-Null
    if ($SourceDir) {
        if (Test-Path -LiteralPath (Join-Path $SourceDir '.git')) {
            Invoke-Checked git.exe @('-C',$SourceDir,'archive','--format=tar','-o',"$Lab\repo.tar",'HEAD')
            Invoke-Checked tar.exe @('-xf','repo.tar','-C','src')
        } else {
            foreach ($part in 'crates','factory','tests') {
                Copy-Item -LiteralPath (Join-Path $SourceDir $part) -Destination (Join-Path "$Lab\src" $part) -Recurse
            }
        }
    } else {
        Get-Verified 'https://codeload.github.com/acaprino/mukade/zip/7249dd0594d97bd30146d76cbcce0d8a3f413940' 'repo.zip' '6DDD04C5A71FBAD9CF415AEBE226EDDEC0A4571124983189FA1C89B313647063'
        Invoke-Checked tar.exe @('-xf','repo.zip','--strip-components','1','-C','src')
    }
    foreach ($entry in $catalog.harnesses) {
        if ($entry.install.kind -ne 'npm' -or ($CoreOnly -and !$entry.core)) { continue }
        $spec = "$($entry.install.package)@$($entry.install.version)"
        $params = @('install','--prefix',"$Lab\$($entry.id)",'--no-audit','--no-fund',$spec)
        if ($entry.install.ignore_scripts) { $params += '--ignore-scripts' }
        Invoke-Checked npm.cmd $params
    }
    if (!$CoreOnly) {
        $hermes = $catalog.harnesses | Where-Object { $_.id -eq 'hermes' }
        $agy = $catalog.harnesses | Where-Object { $_.id -eq 'antigravity' }
        Invoke-Checked npm.cmd @('install','--prefix',"$Lab\tools","pnpm@$($catalog.tools.pnpm)",'--ignore-scripts','--no-audit','--no-fund')
        Invoke-Checked git.exe @('clone','--depth','1','--branch',$hermes.install.tag,$hermes.install.repository,'hermes')
        Invoke-Checked uv.exe @('sync','--directory','hermes','--frozen','--no-dev','--python',$hermes.install.python)
        @"
from pathlib import Path
import sys
sys.path.insert(0,"src/tests/live")
from antigravity import install_windows
install_windows(Path.cwd(), {}, "$($agy.install.version)")
"@ | Set-Content -Encoding Ascii agy.py
        Invoke-Checked uv.exe @('run','--no-project','--python',$agy.install.python,'agy.py')
    }
    if ($DesktopClients) {
        $vscode = $catalog.harnesses | Where-Object { $_.id -eq 'vscode_copilot' }
        $ide = $catalog.harnesses | Where-Object { $_.id -eq 'antigravity_ide' }
        Get-Verified $vscode.install.url 'code.zip' $vscode.install.sha256
        New-Item -Type Directory code | Out-Null
        Invoke-Checked tar.exe @('-xf','code.zip','-C','code')
        Test-Publisher "$Lab\code\Code.exe" $vscode.install.publisher
        Invoke-Checked "$Lab\code\bin\code.cmd" @('--user-data-dir',"$Lab\vsdata",'--extensions-dir',"$Lab\extensions",'--install-extension',$vscode.install.extension)
        Get-Verified $ide.install.url 'ide.exe' $ide.install.sha256
        Test-Publisher "$Lab\ide.exe" $ide.install.publisher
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
