# Opens the window in demo mode and checks that it is still there after a while. The runners
# have no OpenGL, so this also covers starting again with DirectX 12.
param([Parameter(Mandatory)][string]$Exe)

Start-Process $Exe -ArgumentList '--demo', '--lang=en'
Start-Sleep -Seconds 12
$running = Get-Process numa-monitor -ErrorAction SilentlyContinue
$running | Format-Table Id, MainWindowTitle, StartTime
if (-not ($running | Where-Object MainWindowTitle -eq 'NUMA Monitor')) {
    throw 'The window did not open'
}
$running | Stop-Process
