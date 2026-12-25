param([string]$Name, [string]$Exe, [string]$Arguments = '', [int]$Wait = 0)
$a = if ($Arguments) { New-ScheduledTaskAction -Execute $Exe -Argument $Arguments } else { New-ScheduledTaskAction -Execute $Exe }
$p = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive
Register-ScheduledTask -TaskName $Name -Action $a -Principal $p -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 20)) -Force | Out-Null
Start-ScheduledTask -TaskName $Name
Start-Sleep -Milliseconds 1500
"state=" + (Get-ScheduledTask -TaskName $Name).State
for ($i = 0; $i -lt $Wait; $i++) { if ((Get-ScheduledTask -TaskName $Name).State -ne 'Running') { break }; Start-Sleep 1 }
$info = Get-ScheduledTaskInfo -TaskName $Name
"after=" + (Get-ScheduledTask -TaskName $Name).State + " lastResult=" + $info.LastTaskResult
if ($Wait -gt 0) { Unregister-ScheduledTask -TaskName $Name -Confirm:$false }
