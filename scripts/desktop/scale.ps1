# Sets the display scale of the primary display. It changes the real settings of the machine, so a
# person runs it between desktop test runs; no test runs it. Usage: scale.ps1 100|150|200
# Uses DisplayConfigSetDeviceInfo with the undocumented DPI types (-3 reads, -4 sets): the scale
# is a step relative to the one Windows recommends for the display, from the list below.
param([Parameter(Mandatory)][ValidateSet(100, 150, 200)][int]$Scale)
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Sobreiro -Name Display -MemberDefinition @'
[DllImport("user32.dll")]
public static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
[DllImport("user32.dll")]
public static extern int QueryDisplayConfig(uint flags, ref uint paths, byte[] pathInfo,
    ref uint modes, byte[] modeInfo, IntPtr topology);
[DllImport("user32.dll")]
public static extern int DisplayConfigGetDeviceInfo(byte[] packet);
[DllImport("user32.dll")]
public static extern int DisplayConfigSetDeviceInfo(byte[] packet);
'@

# A request packet: type, size, the adapter's LUID (8 bytes) and the source id, then the payload.
function New-Packet([int]$Type, [int]$Size, [byte[]]$Path) {
    $p = New-Object byte[] $Size
    [BitConverter]::GetBytes($Type).CopyTo($p, 0)
    [BitConverter]::GetBytes($Size).CopyTo($p, 4)
    [Array]::Copy($Path, 0, $p, 8, 12)   # adapterId (8) and source id (4)
    , $p
}

# The primary display's source: the active path whose GDI name is the primary screen's.
$paths = 0; $modes = 0
[void][Sobreiro.Display]::GetDisplayConfigBufferSizes(2, [ref]$paths, [ref]$modes)
$pathInfo = New-Object byte[] (72 * $paths)
$modeInfo = New-Object byte[] (64 * $modes)
if ([Sobreiro.Display]::QueryDisplayConfig(2, [ref]$paths, $pathInfo, [ref]$modes, $modeInfo, [IntPtr]::Zero) -ne 0) {
    throw 'QueryDisplayConfig failed'
}
$source = $null
for ($i = 0; $i -lt $paths; $i++) {
    $id = New-Object byte[] 12
    [Array]::Copy($pathInfo, 72 * $i, $id, 0, 12)   # the source's adapterId and id
    $name = New-Packet 1 84 $id                      # DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME
    if ([Sobreiro.Display]::DisplayConfigGetDeviceInfo($name) -eq 0 -and
        [Text.Encoding]::Unicode.GetString($name, 20, 64).TrimEnd([char]0) -eq [Windows.Forms.Screen]::PrimaryScreen.DeviceName) {
        $source = $id; break
    }
}
if (-not $source) { throw 'the primary display was not found' }

# What the display offers: min, current and max steps relative to the recommended scale.
$steps = 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500
$get = New-Packet -3 32 $source
if ([Sobreiro.Display]::DisplayConfigGetDeviceInfo($get) -ne 0) { throw 'reading the scale failed' }
$min = [BitConverter]::ToInt32($get, 20)
$cur = [BitConverter]::ToInt32($get, 24)
$max = [BitConverter]::ToInt32($get, 28)
$recommended = -$min
"scale now: $($steps[$recommended + $cur])%"

$target = [Array]::IndexOf($steps, $Scale) - $recommended
if ($target -lt $min -or $target -gt $max) {
    $offered = ($min..$max | ForEach-Object { $steps[$recommended + $_] }) -join ', '
    throw "this display does not offer $Scale%; it offers $offered%"
}

$set = New-Packet -4 24 $source                      # DISPLAYCONFIG_DEVICE_INFO_SET_DPI_SCALE
[BitConverter]::GetBytes($target).CopyTo($set, 20)
if ([Sobreiro.Display]::DisplayConfigSetDeviceInfo($set) -ne 0) { throw 'setting the scale failed' }

[void][Sobreiro.Display]::DisplayConfigGetDeviceInfo($get)
"scale: $($steps[$recommended + [BitConverter]::ToInt32($get, 24)])%"
