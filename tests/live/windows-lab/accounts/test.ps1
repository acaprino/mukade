# A dedicated interactive test VM with the portable release installed by setup.ps1.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$Lab,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Run='qa',
    [ValidateRange(1,10)][int]$Rounds=3,
    [string]$MukadeDir,
    [switch]$CoreOnly,
    [switch]$Plugins,
    [switch]$Connector,
    [ValidateSet('http','harness','smol','qwen','start')][string[]]$ConnectorSuite,
    [string]$ConnectorExe,
    [string]$Catalog,
    [string[]]$Suite,
    [string[]]$Only,
    [string]$MpCli,
    [switch]$Collect,
    [switch]$AllStores,
    [switch]$Live,
    [switch]$Transfers,
    [switch]$Load
)
$ErrorActionPreference='Stop'
$Lab=(Resolve-Path -LiteralPath $Lab).Path
$AppDir=if ($MukadeDir) { (Resolve-Path -LiteralPath $MukadeDir).Path } else { Join-Path $Lab 'Mukade' }
if (!$Connector -and ($ConnectorSuite -or $ConnectorExe -or $Catalog)) {
    throw 'Use -Connector with -ConnectorSuite, -ConnectorExe or -Catalog'
}
if ($Connector) {
    if ($Plugins -or $Live -or $Transfers -or $Load -or $Suite -or $AllStores -or $MpCli -or $Collect) {
        throw 'Run -Connector separately'
    }
    if (!$ConnectorSuite) { $ConnectorSuite=@('http','harness','start') }
    if (!$ConnectorExe) {$ConnectorExe=Join-Path $AppDir 'mukade.exe'}
    $ConnectorExe=(Resolve-Path -LiteralPath $ConnectorExe).Path
    if ($ConnectorSuite -notcontains 'http' -and $Catalog) {throw 'Use http with -Catalog'}
    if ($ConnectorSuite -notcontains 'harness' -and ($Only -or $CoreOnly)) {throw 'Use harness with -Only or -CoreOnly'}
    if ($CoreOnly -and $Only) {throw 'Choose either -CoreOnly or -Only'}
    if ($CoreOnly) {$Only=@('pi','opencode','claude_code','codex')}
    $failedSuites=@()
    foreach ($part in ($ConnectorSuite | Select-Object -Unique)) {
        $name="conn-$Run-$part"
        $outputDir=Join-Path $Lab "runs\$name"
        if (Test-Path -LiteralPath $outputDir) {throw 'Choose a new -Run for all selected suites'}
    }
    foreach ($part in ($ConnectorSuite | Select-Object -Unique)) {
        $name="conn-$Run-$part"
        try {
            if ($part -eq 'http') {
                $flags=@('--exe',(Resolve-Path -LiteralPath $ConnectorExe).Path,'--out',(Join-Path $Lab "runs\$name"))
                if ($Catalog) { $flags+=@('--catalog',(Resolve-Path -LiteralPath $Catalog).Path) }
                & node.exe (Join-Path $PSScriptRoot 'connector.mjs') @flags
            } elseif ($part -eq 'start') {
                & node.exe (Join-Path $PSScriptRoot 'connector-start.mjs') --exe $ConnectorExe --out (Join-Path $Lab "runs\$name")
            } elseif ($part -eq 'harness') {
                $flags=@('--lab',$Lab,'--run',$name,'--resume','--connector-exe',$ConnectorExe)
                if ($MukadeDir) {$flags+=@('--mukade-dir',$AppDir)}
                if ($Only) {$flags+=@('--only',($Only -join ','))}
                & node.exe (Join-Path $PSScriptRoot 'harness-connector.mjs') @flags
            } else {
                $port=if ($part -eq 'qwen') {19746} else {19747}
                $modelArgs=@{Lab=$Lab;Model=$part;CheckRun=$name;Port=$port;ConnectorExe=$ConnectorExe}
                if ($MukadeDir) {$modelArgs.MukadeDir=$AppDir}
                & (Join-Path $PSScriptRoot 'local-model.ps1') @modelArgs
            }
            if ($LASTEXITCODE) {throw "Exit $LASTEXITCODE"}
        } catch {
            Write-Warning "$name failed. $_"
            $failedSuites+=$name
        }
    }
    if ($failedSuites) {throw "See runs for $($failedSuites -join ', ')"}
    return
}
if (!$Plugins -and ($Suite -or $Only -or $MpCli -or $Collect)) { throw 'Use -Plugins with -Suite, -Only, -MpCli or -Collect' }
if ($Plugins) {
    if ($Live -or $Transfers -or $AllStores -or $Load) { throw 'Run -Plugins separately' }
    $options = @('--lab',$Lab,'--run',$Run)
    if ($MukadeDir) { $options += @('--mukade-dir',$AppDir) }
    if ($CoreOnly -and $Only) { throw 'Choose either -CoreOnly or -Only' }
    if ($Suite) { $options += @('--suite',($Suite -join ',')) }
    if ($Only) { $options += @('--only',($Only -join ',')) }
    if ($MpCli) { $options += @('--mp-cli',(Resolve-Path -LiteralPath $MpCli).Path) }
    if ($Collect) { $options += '--collect' }
    if ($CoreOnly) { $options += @('--only','pi,opencode,claude_code,codex') }
    & node.exe (Join-Path $PSScriptRoot 'plugin-playbook.mjs') @options
    if ($LASTEXITCODE -ne 0) { throw "Plugin checks failed or are blocked. See runs\pl-$Run" }
    return
}
if ($CoreOnly -and $AllStores) { throw 'Pick either CoreOnly or AllStores' }
if ($Transfers -and !$Live) { throw 'Transfers that send follow-up prompts require -Live' }
if ($Live -and !$env:OPENROUTER_API_KEY) { throw 'Set OPENROUTER_API_KEY for this process' }
$active='claude_code,codex,opencode,pi'
if (!$CoreOnly) { $active+=',hermes,deepseek_harness' }
$stores=$active
if ($AllStores) { $stores+=',antigravity,antigravity_ide,vscode_copilot' }
$dir=Join-Path $Lab "runs\$Run"
$script:failed=$false
function Invoke-Probe([string]$File, [string[]]$Params) {
    $all=@('--lab',$Lab,'--run',$Run)
    if ($MukadeDir) { $all+=@('--mukade-dir',$AppDir) }
    & node.exe (Join-Path $PSScriptRoot $File) @all @Params
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "$File returned $LASTEXITCODE"
        $script:failed=$true
    }
}
if ($Live) {
    Invoke-Probe 'guarded.mjs' @('--live','--only',$active)
}
Invoke-Probe 'check.mjs' @('--only',$stores)
if ($Transfers) {
    Invoke-Probe 'guarded.mjs' @('--live','--resume','--only','claude_code')
    Invoke-Probe 'guarded.mjs' @('--live','--resume','--only','codex','--codex-readonly')
}
for ($n=1; $n -le $Rounds; $n++) {
    $start=[DateTime]::UtcNow
    Invoke-Probe 'desktop.mjs' @('--only',$stores)
    $out=Get-Item "$dir\desktop.json" -ErrorAction SilentlyContinue
    if ($out -and $out.LastWriteTimeUtc -ge $start) {
        Copy-Item $out.FullName "$dir\round$n.json"
    }
    Start-Sleep -Seconds 2
}
if ($Load) {
    foreach ($n in 10,250,500,1000,2000) {
        $loadFlags=@('--lab',$Lab,'--run',"perf-$Run",'--folders',"$n")
        if ($MukadeDir) { $loadFlags+=@('--mukade-dir',$AppDir) }
        & node.exe (Join-Path $PSScriptRoot 'desktop.mjs') @loadFlags
        if ($LASTEXITCODE -ne 0) { $script:failed=$true }
        Start-Sleep -Seconds 2
    }
}
Write-Output "Results: $dir"
if ($script:failed) { exit 1 }
