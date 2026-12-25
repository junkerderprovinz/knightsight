param([string]$Script)
$out = 'C:\Users\Public\ks-tisch\elevate.txt'
"start $(Get-Date -f HH:mm:ss) script=$Script" | Out-File $out -Encoding utf8
try {
  $p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $Script)
  "exit=$($p.ExitCode)" | Out-File $out -Append -Encoding utf8
} catch { "error=$($_.Exception.Message)" | Out-File $out -Append -Encoding utf8 }
