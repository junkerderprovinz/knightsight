Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("wtsapi32.dll", SetLastError=true)] public static extern bool WTSIsChildSessionsEnabled(out bool on); }'
$on = $false; $ok = [W]::WTSIsChildSessionsEnabled([ref]$on)
"WTSIsChildSessionsEnabled call=$ok enabled=$on err=$([Runtime.InteropServices.Marshal]::GetLastWin32Error())"
$ts = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server' -EA SilentlyContinue
"fDenyTSConnections=$($ts.fDenyTSConnections)"
$rdp = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp' -EA SilentlyContinue
"UserAuthentication(NLA)=$($rdp.UserAuthentication) SecurityLayer=$($rdp.SecurityLayer)"
Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations' | % { $_.PSChildName }
$pol = Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services' -EA SilentlyContinue
"policies: " + (($pol.PSObject.Properties | ? { $_.Name -notmatch '^PS' } | % { "$($_.Name)=$($_.Value)" }) -join ' ')
$u = Get-LocalUser -Name $env:USERNAME -EA SilentlyContinue
"user=$env:USERNAME source=$($u.PrincipalSource) passwordRequired=$($u.PasswordRequired)"
foreach ($c in '8B918B82-7985-4C24-89DF-C33AD2BBFBCD','A0C63C30-F08D-4AB4-907C-34905D770C7D','A9D7038D-B5ED-472E-9C47-94BEA90A5910','54D38BF7-B1EF-4479-9674-1BD6EA465258') { "CLSID $c " + (Get-ItemProperty "Registry::HKEY_CLASSES_ROOT\CLSID\{$c}" -EA SilentlyContinue).'(default)' }
"mstscax=" + (Get-Item C:\Windows\System32\mstscax.dll).VersionInfo.FileVersion
Get-ScheduledTask -TaskName 'KS-*','ks-*' -EA SilentlyContinue | % TaskName
quser 2>&1
