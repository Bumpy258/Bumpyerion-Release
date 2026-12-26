# A tiny music app for the test: Windows sees a song with a name, and it writes down which buttons were pressed. For powershell.exe.
param([string]$log = "player.log")
$ErrorActionPreference = "Continue"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]
$null = [Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]
$null = [Windows.Media.SystemMediaTransportControls, Windows.Media, ContentType = WindowsRuntime]
$m = New-Object Windows.Media.Playback.MediaPlayer
$m.CommandManager.IsEnabled = $false
$c = $m.SystemMediaTransportControls
$c.IsEnabled = $true; $c.IsPlayEnabled = $true; $c.IsPauseEnabled = $true; $c.IsNextEnabled = $true
$d = $c.DisplayUpdater; $d.Type = 1; $d.MusicProperties.Title = "Test song"; $d.MusicProperties.Artist = "Bumpy"; $d.Update()
$c.PlaybackStatus = 3
Add-Content $log "started $($c.PlaybackStatus)"
$m.Source = [Windows.Media.Core.MediaSource]::CreateFromUri([Uri]"http://127.0.0.1:8098/song.wav"); $m.IsLoopingEnabled = $true; $m.Play()
$null = Register-ObjectEvent -InputObject $c -EventName ButtonPressed -Action { Add-Content $Event.MessageData "pressed $($EventArgs.Button)" } -MessageData (Join-Path $PWD $log) -ErrorAction SilentlyContinue
while ($true) { Start-Sleep -Milliseconds 300 }
