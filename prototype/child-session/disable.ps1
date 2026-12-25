$out = 'C:\Users\Public\ks-tisch\disable.txt'
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSEnableChildSessions(bool on); [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSIsChildSessionsEnabled(out bool on); }'
$r = [W]::WTSEnableChildSessions($false); $e = [Runtime.InteropServices.Marshal]::GetLastWin32Error()
$on = $true; [void][W]::WTSIsChildSessionsEnabled([ref]$on)
"disable=$r err=$e enabledNow=$on" | Out-File $out -Encoding utf8
try { Unregister-ScheduledTask -TaskName 'KS-Tisch-Probe' -Confirm:$false -EA Stop; "task=removed" | Out-File $out -Append -Encoding utf8 }
catch { "task=$($_.Exception.Message)" | Out-File $out -Append -Encoding utf8 }
