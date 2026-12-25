# Da amministratore: Windows entra da solo con l'utente dei test a ogni avvio, e quando si chiude RDP la sessione
# torna sullo schermo virtuale. Alla fine l'utente dei test e' un utente normale, non piu' amministratore.
# Da rilanciare dopo ogni cambio della password dell'utente.
param([string]$Utente = 'tester', [securestring]$Password)
$ErrorActionPreference = 'Stop'
$base = Join-Path $env:ProgramFiles 'VmTest'

if (-not $Password) { $Password = Read-Host "Incolla la password di $Utente (tasto destro) e premi Invio" -AsSecureString }
$chiara = (New-Object Net.NetworkCredential('', $Password)).Password
Add-Type -AssemblyName System.DirectoryServices.AccountManagement
$macchina = New-Object DirectoryServices.AccountManagement.PrincipalContext('Machine')
if (-not $macchina.ValidateCredentials($Utente, $chiara)) { throw "La password non e' quella di ${Utente}: non ho cambiato niente." }

# La password va nei segreti LSA, dove la mette anche Autologon di Sysinternals: mai in chiaro nel registro.
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
public static class SegretoLsa {
    [StructLayout(LayoutKind.Sequential)] struct Testo { public ushort Length, MaximumLength; public IntPtr Buffer; }
    [StructLayout(LayoutKind.Sequential)] struct Attributi { public int Length; public IntPtr Root, Name; public int Flags; public IntPtr Sd, Qos; }
    [DllImport("advapi32.dll")] static extern int LsaOpenPolicy(IntPtr system, ref Attributi a, int access, out IntPtr policy);
    [DllImport("advapi32.dll")] static extern int LsaStorePrivateData(IntPtr policy, ref Testo key, ref Testo data);
    [DllImport("advapi32.dll")] static extern int LsaClose(IntPtr policy);
    [DllImport("advapi32.dll")] static extern int LsaNtStatusToWinError(int status);
    static Testo Crea(string s) {
        return new Testo { Buffer = Marshal.StringToHGlobalUni(s), Length = (ushort)(s.Length * 2), MaximumLength = (ushort)(s.Length * 2 + 2) };
    }
    static void Controlla(int status) { if (status != 0) throw new Win32Exception(LsaNtStatusToWinError(status)); }
    public static void Salva(string nome, string valore) {
        var a = new Attributi(); IntPtr policy;
        Controlla(LsaOpenPolicy(IntPtr.Zero, ref a, 0x20 /* POLICY_CREATE_SECRET */, out policy));
        Testo k = Crea(nome), v = Crea(valore);
        try { Controlla(LsaStorePrivateData(policy, ref k, ref v)); }
        finally { Marshal.FreeHGlobal(k.Buffer); Marshal.ZeroFreeGlobalAllocUnicode(v.Buffer); LsaClose(policy); }
    }
}
'@
[SegretoLsa]::Salva('DefaultPassword', $chiara)
$winlogon = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
Set-ItemProperty $winlogon AutoAdminLogon '1'
Set-ItemProperty $winlogon DefaultUserName $Utente
Set-ItemProperty $winlogon DefaultDomainName $env:COMPUTERNAME
Remove-ItemProperty $winlogon DefaultPassword, AutoLogonCount -ErrorAction SilentlyContinue
# Senza questo la password scade dopo 42 giorni e l'accesso automatico si ferma.
Set-LocalUser $Utente -PasswordNeverExpires $true

# Evento 24 = sessione RDP scollegata.
$classe = Get-CimClass -Namespace Root/Microsoft/Windows/TaskScheduler -ClassName MSFT_TaskEventTrigger
$quando = New-CimInstance -CimClass $classe -ClientOnly
$quando.Enabled = $true
$quando.Subscription = '<QueryList><Query Id="0"><Select Path="Microsoft-Windows-TerminalServices-LocalSessionManager/Operational">*[System[EventID=24]]</Select></Query></QueryList>'
$azione = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$base\torna-console.ps1`" -Utente $Utente"
Register-ScheduledTask -TaskName 'VmTest torna alla console' -Trigger $quando -Action $azione -User 'SYSTEM' -RunLevel Highest -Force | Out-Null

# SID fissi: Utenti, Utenti desktop remoto, Administrators.
$sid = (Get-LocalUser $Utente).SID.Value
foreach ($gruppo in 'S-1-5-32-545', 'S-1-5-32-555') {
    if ($sid -notin (Get-LocalGroupMember -SID $gruppo).SID.Value) { Add-LocalGroupMember -SID $gruppo -Member $Utente }
}
if ($sid -in (Get-LocalGroupMember -SID 'S-1-5-32-544').SID.Value) { Remove-LocalGroupMember -SID 'S-1-5-32-544' -Member $Utente }
Write-Host "Fatto: dal prossimo avvio Windows entra da solo come $Utente, utente normale."
