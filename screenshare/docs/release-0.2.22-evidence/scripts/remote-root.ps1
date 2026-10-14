param([Parameter(Mandatory)][string]$RemoteCommand,[Parameter(Mandatory)][SecureString]$Password)
$ErrorActionPreference='Stop'
$taskStart=[Diagnostics.ProcessStartInfo]::new('ssh.exe')
foreach($taskArg in @('-T','-o','BatchMode=yes','scr@192.168.1.16',"sudo -S -p '' $RemoteCommand")){$taskStart.ArgumentList.Add($taskArg)}
$taskStart.UseShellExecute=$false;$taskStart.RedirectStandardInput=$true
$taskChild=[Diagnostics.Process]::Start($taskStart)
$taskChild.StandardInput.WriteLine([Net.NetworkCredential]::new('',$Password).Password);$taskChild.StandardInput.Close()
$taskChild.WaitForExit();exit $taskChild.ExitCode
