# Porta lo schermo alla risoluzione chiesta, o alla piu' grande che ci sta dentro.
param([int]$Larghezza = 1920, [int]$Altezza = 1080)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Schermo {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Modo {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string DeviceName;
        public short SpecVersion, DriverVersion, Size, DriverExtra;
        public int Fields, PositionX, PositionY, Orientation, FixedOutput;
        public short Color, Duplex, YResolution, TTOption, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string FormName;
        public short LogPixels;
        public int BitsPerPel, PelsWidth, PelsHeight, DisplayFlags, DisplayFrequency;
        public int ICMMethod, ICMIntent, MediaType, DitherType, Reserved1, Reserved2, PanningWidth, PanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string device, int n, ref Modo m);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettings(ref Modo m, int flags);
    public static string Imposta(int larghezza, int altezza) {
        Modo m = new Modo(), scelto = new Modo();
        m.Size = (short)Marshal.SizeOf(typeof(Modo));
        for (int n = 0; EnumDisplaySettings(null, n, ref m); n++)
            if (m.BitsPerPel == 32 && m.PelsWidth <= larghezza && m.PelsHeight <= altezza
                && (long)m.PelsWidth * m.PelsHeight > (long)scelto.PelsWidth * scelto.PelsHeight) scelto = m;
        if (scelto.PelsWidth == 0) return "nessuna risoluzione adatta";
        scelto.Fields = 0x80000 | 0x100000; // larghezza e altezza
        return scelto.PelsWidth + "x" + scelto.PelsHeight + ", esito " + ChangeDisplaySettings(ref scelto, 0) + " (0 = riuscito)";
    }
}
'@
Write-Host "Schermo: $([Schermo]::Imposta($Larghezza, $Altezza))"
