# Prepara Windows per i test: programmi, energia, aggiornamenti, ritorno alla console. Google lo lancia come SYSTEM
# a ogni avvio della VM; dopo la prima volta riuscita non fa piu' niente. Lo stato va sulla porta seriale (vm.sh attendi).
# -Cartella prende gli altri script da una cartella invece che dai metadati della VM (serve alle prove).
param([string]$Cartella)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

# In Programmi un utente normale non puo' scrivere: da qui SYSTEM esegue torna-console.ps1.
$base = Join-Path $env:ProgramFiles 'VmTest'
$fatto = Join-Path $base 'pronta.txt'
$tmp = Join-Path $env:SystemRoot 'Temp\vmtest'

function Scarica($url, $file, $sha256) {
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $file
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $sha256) { throw "SHA-256 diverso da quello pubblicato: $url" }
}
function ScaricaDaGitHub($repo, $nome) {
    $r = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$repo/releases/latest"
    $a = @($r.assets | Where-Object { $_.name -like $nome })[0]
    if (-not $a -or $a.digest -notlike 'sha256:*') { throw "$repo $($r.tag_name): manca $nome o il suo SHA-256" }
    $file = Join-Path $tmp $a.name
    Scarica $a.browser_download_url $file $a.digest.Substring(7)
    return $file
}
function Installa($programma, $argomenti) {
    $p = Start-Process $programma -ArgumentList $argomenti -Wait -PassThru
    if ($p.ExitCode -notin 0, 3010) { throw "$programma e' uscito con codice $($p.ExitCode)" }
}
function Registro($chiave, $nome, $valore, $tipo = 'DWord') {
    if (-not (Test-Path $chiave)) { New-Item $chiave -Force | Out-Null }
    New-ItemProperty $chiave -Name $nome -Value $valore -PropertyType $tipo -Force | Out-Null
}
function Passo($testo) { Write-Host "VMTEST $testo" }

if (Test-Path $fatto) { Passo 'PRONTA (gia preparata)'; return }
try {
    New-Item -ItemType Directory -Force $base, $tmp | Out-Null

    Passo 'script'
    foreach ($nome in 'accesso-automatico', 'attiva', 'avvia-claude', 'torna-console', 'schermo', 'prova-schermo') {
        $file = Join-Path $base "$nome.ps1"
        if ($Cartella) { Copy-Item (Join-Path $Cartella "$nome.ps1") $file -Force; continue }
        $web = New-Object Net.WebClient
        $web.Headers['Metadata-Flavor'] = 'Google'
        $web.DownloadFile("http://metadata.google.internal/computeMetadata/v1/instance/attributes/$nome", $file)
    }

    Passo 'schermo sempre acceso, niente blocco, niente riavvii per gli aggiornamenti'
    foreach ($cosa in 'monitor-timeout-ac', 'standby-timeout-ac', 'hibernate-timeout-ac') { powercfg /change $cosa 0 }
    Registro 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' 'InactivityTimeoutSecs' 0
    # 2 = avvisa e basta: gli aggiornamenti si installano a mano, prima di una foto del disco.
    $au = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'
    Registro $au 'AUOptions' 2
    Registro $au 'NoAutoRebootWithLoggedOnUsers' 1
    Registro 'HKLM:\SOFTWARE\Microsoft\ServerManager' 'DoNotOpenServerManagerAtLogon' 1
    Registro 'HKLM:\SOFTWARE\Policies\Microsoft\Edge' 'HideFirstRunExperience' 1
    Registro 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE' 'DisablePrivacyExperience' 1
    Registro 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' 'LongPathsEnabled' 1

    Passo 'Git, GitHub CLI, uv'
    Installa (ScaricaDaGitHub 'git-for-windows/git' 'Git-*-64-bit.exe') '/VERYSILENT /NORESTART /SUPPRESSMSGBOXES /SP-'
    & "$env:ProgramFiles\Git\cmd\git.exe" config --system core.longpaths true
    Installa 'msiexec.exe' "/i `"$(ScaricaDaGitHub 'cli/cli' 'gh_*_windows_amd64.msi')`" /qn /norestart"
    Expand-Archive (ScaricaDaGitHub 'astral-sh/uv' 'uv-x86_64-pc-windows-msvc.zip') "$env:ProgramFiles\uv" -Force
    $path = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    if ($path -notlike '*\uv*') { [Environment]::SetEnvironmentVariable('Path', "$path;$env:ProgramFiles\uv", 'Machine') }

    Passo 'Node.js 24'
    # In due passaggi: Windows PowerShell passa l'elenco JSON come un oggetto solo.
    $versioni = Invoke-RestMethod -UseBasicParsing 'https://nodejs.org/dist/index.json'
    $v = @($versioni | Where-Object { $_.version -like 'v24.*' })[0].version
    $msi = "node-$v-x64.msi"
    $somme = (Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/$v/SHASUMS256.txt").Content
    $sha = [regex]::Match($somme, "(?m)^([0-9a-f]{64})\s+$([regex]::Escape($msi))\s*$").Groups[1].Value
    Scarica "https://nodejs.org/dist/$v/$msi" "$tmp\$msi" $sha
    Installa 'msiexec.exe' "/i `"$tmp\$msi`" /qn /norestart"

    Passo 'WebView2'
    $wv = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
    if (-not (Test-Path $wv)) {
        Invoke-WebRequest -UseBasicParsing 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile "$tmp\webview2.exe"
        $firma = Get-AuthenticodeSignature "$tmp\webview2.exe"
        if ($firma.Status -ne 'Valid' -or $firma.SignerCertificate.Subject -notlike '*O=Microsoft Corporation*') { throw 'WebView2: firma non valida' }
        Installa "$tmp\webview2.exe" '/silent /install'
    }

    Passo 'collegamento sul desktop'
    $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:PUBLIC\Desktop\Attiva la macchina di test.lnk")
    $l.TargetPath = 'powershell.exe'
    $l.Arguments = "-NoProfile -ExecutionPolicy Bypass -NoExit -File `"$base\attiva.ps1`""
    $l.Save()

    Remove-Item $tmp -Recurse -Force
    Get-Date -Format s | Set-Content $fatto
    Passo 'PRONTA'
} catch {
    # Al prossimo avvio riprova da capo: ogni passo si puo' ripetere.
    Passo "ERRORE $($_.Exception.Message) (riga $($_.InvocationInfo.ScriptLineNumber))"
    exit 1
}
