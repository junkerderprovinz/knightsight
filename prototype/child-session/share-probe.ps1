$out = Join-Path $env:PUBLIC "ks-share.txt"
Remove-Item $out -EA SilentlyContinue
$ps = "`$r = @(); foreach (`$p in '\\BOTTICH\code\ablage','\\192.168.10.10\code\ablage','\\bottich.lol\code\ablage') { `$r += `$p + ' ' + (Test-Path `$p) }; `$r += 'session ' + (Get-Process -Id `$PID).SessionId; `$r += (net use | Out-String); `$r | Out-File '$out' -Encoding utf8"
$a = New-ScheduledTaskAction -Execute 'conhost.exe' -Argument ('--headless powershell.exe -NoProfile -EncodedCommand ' + [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($ps)))
$p = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive
Register-ScheduledTask -TaskName ks-share-probe -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries) -Force | Out-Null
Start-ScheduledTask -TaskName ks-share-probe
foreach ($i in 1..360) { if ((Test-Path $out) -and (Get-Item $out).Length) { break }; Start-Sleep -Milliseconds 250 }
Start-Sleep 1
Unregister-ScheduledTask -TaskName ks-share-probe -Confirm:$false
Get-Content $out; Remove-Item $out -EA SilentlyContinue
