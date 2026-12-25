# Prova che il desktop resta usabile quando nessuno e' collegato: a ogni giro cambia colore a un pulsante, lo rilegge da
# un'immagine dello schermo e lo clicca col mouse. Un giro fallito finisce nel CSV e l'uscita e' 1.
param([double]$Minuti = 30, [int]$OgniSecondi = 15, [string]$Uscita = "$HOME\Lavoro\prova-schermo")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
public static class Topo {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(int flags, int dx, int dy, int data, int extra);
}
'@
[void][Topo]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $Uscita | Out-Null
$csv = Join-Path $Uscita "$(Get-Date -Format yyyyMMdd-HHmmss).csv"
$script:clic = 0
$finestra = New-Object Windows.Forms.Form -Property @{ Text = 'Prova schermo'; TopMost = $true; StartPosition = 'Manual'; Left = 40; Top = 40; Width = 320; Height = 220 }
$pulsante = New-Object Windows.Forms.Button -Property @{ Dock = 'Fill'; FlatStyle = 'Flat' }
$pulsante.Add_Click({ $script:clic++ })
$finestra.Controls.Add($pulsante)
$finestra.Show()
function Attendi($ms) { $fine = [DateTime]::Now.AddMilliseconds($ms); while ([DateTime]::Now -lt $fine) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 } }

$giri = 0; $falliti = 0
$fine = (Get-Date).AddMinutes($Minuti)
do {
    $giri++
    $rosso = 40 + ($giri % 5) * 40
    $colore = [Drawing.Color]::FromArgb($rosso, 120, 200)
    $pulsante.BackColor = $colore; $pulsante.FlatAppearance.MouseOverBackColor = $colore
    $immagine = $false; $cliccato = $false; $nota = ''
    try {
        $finestra.Activate(); Attendi 400
        $p = $pulsante.PointToScreen((New-Object Drawing.Point 60, 60))
        $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bmp = New-Object Drawing.Bitmap $area.Width, $area.Height
        $g = [Drawing.Graphics]::FromImage($bmp)
        try {
            $g.CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
            $visto = $bmp.GetPixel($p.X, $p.Y)
            $immagine = [Math]::Abs($visto.R - $rosso) -le 8 -and [Math]::Abs($visto.G - 120) -le 8 -and [Math]::Abs($visto.B - 200) -le 8
            $nota = "$($area.Width)x$($area.Height)"
            $bmp.Save((Join-Path $Uscita 'ultima.png'))
        } finally { $g.Dispose(); $bmp.Dispose() }
        $prima = $script:clic
        [void][Topo]::SetCursorPos($p.X, $p.Y)
        [Topo]::mouse_event(2, 0, 0, 0, 0); [Topo]::mouse_event(4, 0, 0, 0, 0)
        Attendi 400
        $cliccato = $script:clic -gt $prima
    } catch { $nota = $_.Exception.Message }
    if (-not ($immagine -and $cliccato)) { $falliti++ }
    [pscustomobject]@{ ora = Get-Date -Format s; immagine = $immagine; clic = $cliccato; nota = $nota } | Export-Csv $csv -Append -NoTypeInformation
    if ((Get-Date) -lt $fine) { Attendi ($OgniSecondi * 1000) }
} while ((Get-Date) -lt $fine)
$finestra.Close()
Write-Host "$giri giri, $falliti falliti. Dettagli: $csv"
if ($falliti) { exit 1 }
