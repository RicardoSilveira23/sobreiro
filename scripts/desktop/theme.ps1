# Switches the whole desktop between the light and the dark theme. It changes the real settings of
# the machine (SystemUsesLightTheme and AppsUseLightTheme), so a person runs it between desktop
# test runs; no test runs it. Usage: theme.ps1 light|dark
param([Parameter(Mandatory)][ValidateSet('light', 'dark')][string]$Theme)
$ErrorActionPreference = 'Stop'

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$value = if ($Theme -eq 'light') { 1 } else { 0 }
Set-ItemProperty -Path $key -Name SystemUsesLightTheme -Type DWord -Value $value
Set-ItemProperty -Path $key -Name AppsUseLightTheme -Type DWord -Value $value

Add-Type -Namespace Sobreiro -Name Broadcast -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, UIntPtr wParam, string lParam,
    uint flags, uint timeout, out UIntPtr result);
'@
$result = [UIntPtr]::Zero
# HWND_BROADCAST, WM_SETTINGCHANGE, SMTO_ABORTIFHUNG, 5 s per window.
[void][Sobreiro.Broadcast]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero,
    'ImmersiveColorSet', 2, 5000, [ref]$result)

$now = Get-ItemProperty -Path $key
"theme: $(if ($now.SystemUsesLightTheme -eq 1) { 'light' } else { 'dark' }) (SystemUsesLightTheme=$($now.SystemUsesLightTheme), AppsUseLightTheme=$($now.AppsUseLightTheme))"
