BeforeAll {
    $setup = Convert-Path "$PSScriptRoot/../target/AdzerSound-Setup.exe"
    $program = "$env:ProgramFiles\AdzerSound\AdzerSound.exe"
    $settings = 'HKCU:\Software\AdzerSound'
    $memory = 'HKEY_CURRENT_USER\Software\AdzerSound\Receivers\uuid:none'
    $autostart = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $shell = 'HKLM:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
    $entries = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
    $devices = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\MMDevices\Audio'
    $deviceName = '{a45c254e-df1c-4efd-8020-67d146a850e0},2'
    $driverName = '{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
    $formFactor = '{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0'
    $states = @{ 0x00000001 = 'on'; 0x10000001 = 'off' }
    $menu = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\AdzerSound.lnk"
    $desktop = "$env:PUBLIC\Desktop\AdzerSound.lnk"
    $parameters = "$env:APPDATA\AdzerSound"
    $places = @(
        "$env:ProgramFiles\AdzerSound"
        $menu
        $desktop
        "$entries\AdzerSound"
        "$entries\VB:VBCABLE {87459874-1236-4469}"
        'HKLM:\Software\AdzerSound'
        $settings
        $parameters
    )

    function Wait-Until([scriptblock]$condition, [int]$seconds = 60) {
        $limit = (Get-Date).AddSeconds($seconds)
        while (-not (& $condition)) {
            if ((Get-Date) -gt $limit) { throw "not in $seconds s: $condition" }
            Start-Sleep -Milliseconds 500
        }
    }

    function Invoke-Setup([string]$path, [string]$arguments) {
        $run = Start-Process $path $arguments -PassThru
        if (-not $run.WaitForExit(240000)) { throw "$path $arguments does not end" }
        $run.ExitCode
    }

    function Uninstall-Program {
        $path, $arguments = (Get-ItemProperty "$entries\AdzerSound").QuietUninstallString -split '(?<=") '
        Invoke-Setup $path.Trim('"') $arguments
        try { Wait-Until { -not (Test-Path "$entries\AdzerSound") } 120 } catch {
            Start-Process $program remove -RedirectStandardError "$TestDrive\remove.txt" -Wait
            throw "$_; remove: $(Get-Content "$TestDrive\remove.txt" -Raw)"
        }
    }

    function Get-Device([string]$flow) {
        Get-ChildItem "$devices\$flow" | ForEach-Object {
            $own = Get-ItemProperty "$($_.PSPath)\Properties"
            $state = $states[$_.GetValue('DeviceState')]
            if ($state -and $own.$driverName -eq 'VB-Audio Virtual Cable') {
                [pscustomobject]@{ Id = $_.PSChildName; Stereo = $own.$formFactor -eq 1; Name = "$($own.$deviceName): $state" }
            }
        }
    }

    function Get-Cable {
        'Render', 'Capture' | ForEach-Object { Get-Device $_ } | ForEach-Object Name | Sort-Object
    }

    function Get-Trace {
        $places | Where-Object { Test-Path $_ }
        'AdzerSound' -in (Get-Item $autostart -ErrorAction Ignore).Property
        (Get-NetFirewallRule -DisplayName AdzerSound -ErrorAction Ignore).DisplayName
        (Get-Process AdzerSound -ErrorAction Ignore).Name
        Get-Cable
    }

    function Set-Receiver([string]$place = 'http://127.0.0.1:9/') {
        [Microsoft.Win32.Registry]::SetValue($memory, 'Name', 'Living room')
        [Microsoft.Win32.Registry]::SetValue($memory, 'Places', [string[]]@($place))
        New-ItemProperty $settings Receiver -Value 'uuid:none' -Force
    }

    function Connect-Receiver([string]$refused) {
        if ($receiver) { $receiver.Dispose() }
        $script:receiver = [AdzerSound.Receiver]::new($refused)
        Get-Process AdzerSound | Stop-Process -PassThru | Wait-Process
        Set-Receiver $receiver.Place
        New-ItemProperty $settings Left -Value ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) -PropertyType QWord -Force
        Start-Process $program
        Wait-Until { $receiver.Played -gt 5 }
    }

    function Get-Memory([string]$name) {
        $key = Get-Item "$settings\$name" -ErrorAction Ignore
        foreach ($value in $key.Property) { "$value = $($key.GetValue($value))" }
    }

    function Get-ReceiverName {
        [Microsoft.Win32.Registry]::GetValue($memory, 'Name', $null)
    }

    function New-Tone([string]$path) {
        $rate = 48000
        $samples = foreach ($index in 0..($rate - 1)) {
            [int16](16000 * [Math]::Sin(2 * [Math]::PI * 1000 * $index / $rate))
        }
        $file = [IO.BinaryWriter][IO.File]::Create($path)
        $file.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
        $file.Write([int](36 + $rate * 2))
        $file.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
        $file.Write([int]16)
        $file.Write([int16]1)
        $file.Write([int16]1)
        $file.Write([int]$rate)
        $file.Write([int]($rate * 2))
        $file.Write([int16]2)
        $file.Write([int16]16)
        $file.Write([Text.Encoding]::ASCII.GetBytes('data'))
        $file.Write([int]($rate * 2))
        $samples | ForEach-Object { $file.Write([int16]$_) }
        $file.Close()
    }

    function Get-Report([scriptblock]$meanwhile) {
        New-Tone "$TestDrive\tone.wav"
        $player = [Media.SoundPlayer]::new("$TestDrive\tone.wav")
        $player.PlayLooping()
        $listening = Start-Process $program 'listen 4' -RedirectStandardOutput "$TestDrive\report.txt" -PassThru
        if ($meanwhile) { & $meanwhile $listening.Handle | Out-Null }
        $listening.WaitForExit()
        $player.Stop()
        Get-Content "$TestDrive\report.txt" -Raw
    }

    Add-Type -Namespace AdzerSound -Name Processes -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr process);
'@

    . "$PSScriptRoot/receiver.ps1"
    Start-Service Audiosrv
}

Describe 'a computer without VB-CABLE' {
    BeforeAll { $before = @(Get-Trace) }

    It 'gets the program and VB-CABLE' {
        Invoke-Setup $setup '/S' | Should -Be 0
        (Get-Cable) -replace '.*: ' | Sort-Object | Should -Be 'off', 'off', 'on'
        $menu | Should -Exist
        (Get-NetFirewallRule -DisplayName AdzerSound).Enabled | Should -Be 'True'
        Wait-Until { (Get-ItemProperty $autostart -ErrorAction Ignore).AdzerSound -eq "`"$program`"" }
        (Get-Process AdzerSound).Path | Should -Be $program
    }

    It 'gives the sound of Windows to the program' {
        $report = Get-Report
        $report -match 'kHz (-?\w+)' | Should -BeTrue
        [double]$Matches[1] | Should -BeGreaterThan -40 -Because $report
    }

    It 'loses no sound while Windows holds the program' {
        $report = Get-Report {
            param($program)
            Start-Sleep 2
            [AdzerSound.Processes]::NtSuspendProcess($program)
            Start-Sleep -Milliseconds 500
            [AdzerSound.Processes]::NtResumeProcess($program)
        }
        $report | Should -Match 'capture was silent for'
        $report | Should -Not -Match 'gap in the sound'
    }

    It 'closes itself and keeps the settings on update' {
        Set-Receiver
        New-Item $parameters -ItemType Directory
        Set-Content "$parameters\AdzerSound.toml" '[common]', 'delay.24 = 1.5'
        $running = Get-Process AdzerSound
        $running.Handle | Should -Not -BeNullOrEmpty
        Invoke-Setup $setup '/S' | Should -Be 0
        $running.ExitCode | Should -Be 0
        Wait-Until { (Get-Cable) -contains 'Living room: on' }
        Get-ReceiverName | Should -Be 'Living room'
        Get-Content "$parameters\AdzerSound.toml" | Should -Be '[common]', 'delay.24 = 1.5'
    }

    It 'is as before after removal and a restart of the sound of Windows' {
        Uninstall-Program
        Restart-Service AudioEndpointBuilder -Force
        Start-Service Audiosrv
        Get-Trace | Should -Be $before
    }
}

Describe 'a computer with its own VB-CABLE' {
    BeforeAll {
        7z x $setup "-o$TestDrive\setup" '-ir!cable' | Out-Null
        $cable = Get-ChildItem "$TestDrive\setup" -Recurse -Filter VBCABLE_Setup_x64.exe
        Invoke-Setup $cable.FullName '-i -h'
        Wait-Until { Get-Cable }
        foreach ($output in Get-Device Render) {
            if ($output.Stereo) { [AdzerSound.Output]::Rename($output.Id, 'My cable') } else { [AdzerSound.Output]::Hide($output.Id) }
        }
        $before = @(Get-Trace)
    }

    It 'gets a shortcut on the desktop from the windows of the installer' {
        $pages = @(& "$PSScriptRoot/wizard.ps1" $setup $TestDrive)
        $pages | Should -HaveCount 2
        $pages[1] | Should -Match 'Create a desktop shortcut'
        $desktop | Should -Exist
    }

    It 'gives VB-CABLE the name of the receiver' {
        Wait-Until { Test-Path $settings }
        Set-Receiver
        Wait-Until { (Get-Cable) -contains 'Living room: on' }
    }

    It 'stays while Explorer restarts' {
        $running = Get-Process AdzerSound
        Set-ItemProperty $shell AutoRestartShell 0
        try {
            Stop-Process -Name explorer -Force -PassThru | Wait-Process
            New-ItemProperty $settings Language -Value ru
            Wait-Until { $running.HasExited -or [AdzerSound.Menu]::Status() -match '\p{IsCyrillic}' } 10
            Start-Sleep 1
        } finally {
            Set-ItemProperty $shell AutoRestartShell 1
            Remove-ItemProperty $settings Language
            Start-Process explorer
        }
        $running.HasExited | Should -BeFalse
        Wait-Until { [AdzerSound.Menu]::Status() -notmatch '\p{IsCyrillic}' } 10
    }

    It 'plays FLAC on a receiver which names it, without a stop' {
        Connect-Receiver
        $receiver.Mime | Should -Be 'audio/flac'
        $receiver.Stops | Should -Be 0
        Get-Memory Refused | Should -BeNullOrEmpty
    }

    It 'plays WAV on a receiver which refuses FLAC and remembers it' {
        Connect-Receiver 'audio/flac'
        $receiver.Mime | Should -Be 'audio/wav'
        Get-Memory Refused | Should -Match '^uuid:none 127\.0\.0\.1 FLAC '
    }

    It 'lets the receiver go when it is chosen again and takes it back with the next choice' {
        [AdzerSound.Menu]::Open() | Should -BeTrue
        Enter-Menu 'Living room'
        Wait-Until { $receiver.State -eq 'STOPPED' } 10
        Start-Sleep 5
        $receiver.State | Should -Be 'STOPPED'
        [AdzerSound.Menu]::Open() | Should -BeTrue
        Enter-Menu 'Living room'
        Wait-Until { $receiver.Played -gt 5 }
    }

    It 'adds to the delay from the menu, which stays open' {
        [AdzerSound.Menu]::Open() | Should -BeTrue
        Enter-Menu 'Delay', '+0.1 s', '+0.1 s'
        Wait-Until { (Get-Memory Extra) -match '^uuid:none 127\.0\.0\.1 \d+/24 = 200$' } 10
        [AdzerSound.Menu]::Shows('+0.1 s') | Should -BeTrue
    }

    It 'opens its parameters in Notepad from the menu' {
        Enter-Menu 'Advanced settings…'
        Wait-Until { Get-Process notepad -ErrorAction Ignore } 10
        Stop-Process -Name notepad
        Get-Content "$parameters\AdzerSound.toml" -First 1 | Should -Be '# AdzerSound settings'
        $receiver.Dispose()
    }

    It 'keeps VB-CABLE as it was after removal' {
        $before | Should -Contain 'My cable: on'
        $before | Should -Contain 'CABLE Output: on'
        $before -match ': off$' | Should -HaveCount 1
        Uninstall-Program
        Get-Trace | Should -Be $before
    }
}
