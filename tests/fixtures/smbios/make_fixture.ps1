# Builds a SMBIOS test fixture from this PC's firmware table.
#
# Keeps only the type 17 (Memory Device) structures and the end-of-table marker
# (type 127). Serial number, asset tag and firmware version are dropped, and the
# string section of each structure is rebuilt with only the strings still used.
#
# Usage: powershell -ExecutionPolicy Bypass -File make_fixture.ps1 <output.bin>
param([Parameter(Mandatory = $true)][string]$Out)

$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Fw {
    [DllImport("kernel32.dll")]
    public static extern uint GetSystemFirmwareTable(uint sig, uint id, byte[] buf, uint size);
}
'@

$sig = [uint32]0x52534D42  # 'RSMB'
$size = [Fw]::GetSystemFirmwareTable($sig, 0, $null, 0)
if ($size -eq 0) { throw 'GetSystemFirmwareTable failed' }
$raw = New-Object byte[] $size
[void][Fw]::GetSystemFirmwareTable($sig, 0, $raw, $size)

# RawSMBIOSData: 8-byte header, table length (u32 LE) at offset 4.
$len = [BitConverter]::ToUInt32($raw, 4)
$table = $raw[8..(8 + $len - 1)]

$keep = @(0x10, 0x11, 0x17, 0x1A)   # device locator, bank locator, manufacturer, part number
$drop = @(0x18, 0x19, 0x2B)         # serial number, asset tag, firmware version
$result = New-Object System.Collections.Generic.List[byte]

$i = 0
while ($i + 4 -le $table.Length) {
    $type = $table[$i]
    $slen = $table[$i + 1]
    # Find the double NUL that ends the string section.
    $j = $i + $slen
    while ($j + 1 -lt $table.Length -and -not ($table[$j] -eq 0 -and $table[$j + 1] -eq 0)) { $j++ }
    $strings = @()
    if ($j -gt $i + $slen) {
        $strings = [Text.Encoding]::ASCII.GetString($table, $i + $slen, $j - ($i + $slen)).Split([char]0)
    }

    if ($type -eq 17) {
        $formatted = [byte[]]$table[$i..($i + $slen - 1)]
        foreach ($off in $drop) { if ($off -lt $slen) { $formatted[$off] = 0 } }
        $newStrings = New-Object System.Collections.Generic.List[string]
        foreach ($off in $keep) {
            if ($off -ge $slen) { continue }
            $idx = $formatted[$off]
            if ($idx -eq 0 -or $idx -gt $strings.Count) { $formatted[$off] = 0; continue }
            $value = $strings[$idx - 1]
            $pos = $newStrings.IndexOf($value)
            if ($pos -lt 0) { $newStrings.Add($value); $pos = $newStrings.Count - 1 }
            $formatted[$off] = [byte]($pos + 1)
        }
        $result.AddRange($formatted)
        if ($newStrings.Count -eq 0) {
            $result.Add(0); $result.Add(0)
        } else {
            foreach ($s in $newStrings) { $result.AddRange([Text.Encoding]::ASCII.GetBytes($s)); $result.Add(0) }
            $result.Add(0)
        }
    }
    if ($type -eq 127) {
        $result.AddRange([byte[]]$table[$i..($j + 1)])
        break
    }
    $i = $j + 2
}

[IO.File]::WriteAllBytes($Out, $result.ToArray())
"Wrote $($result.Count) bytes to $Out"
