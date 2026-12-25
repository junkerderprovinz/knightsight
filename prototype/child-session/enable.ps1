$out = 'C:\Users\Public\ks-tisch\enable.txt'
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSEnableChildSessions(bool on); [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSIsChildSessionsEnabled(out bool on); }'
$r = [W]::WTSEnableChildSessions($true); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
$on = $false; [void][W]::WTSIsChildSessionsEnabled([ref]$on)
"enable=$r err=$e enabledNow=$on" | Out-File $out -Encoding utf8
$probe = '\\192.168.10.10\code\ablage\ks-tisch\ks-tisch-probe.exe'
$cmd = "for (`$i = 0; `$i -lt 90; `$i++) { if (Test-Path '$probe') { break }; Start-Sleep 1 }; & '$probe'"
$a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument ('-NoProfile -WindowStyle Hidden -EncodedCommand ' + [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($cmd)))
$t = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$p = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive
$s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -MultipleInstances Parallel
try { Register-ScheduledTask -TaskName 'KS-Tisch-Probe' -Action $a -Trigger $t -Principal $p -Settings $s -Force | Out-Null; "task=registered" | Out-File $out -Append -Encoding utf8 }
catch { "task=failed $($_.Exception.Message)" | Out-File $out -Append -Encoding utf8 }
