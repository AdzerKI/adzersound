BeforeAll {
    $setup = Convert-Path "$PSScriptRoot/../target/AdzerSound-Setup.exe"
    $program = "$env:ProgramFiles\AdzerSound\AdzerSound.exe"
    $settings = 'HKCU:\Software\AdzerSound'
    $memory = 'HKEY_CURRENT_USER\Software\AdzerSound\Receivers\uuid:none'
    $autostart = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $entries = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
    $devices = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\MMDevices\Audio'
    $deviceName = '{a45c254e-df1c-4efd-8020-67d146a850e0},2'
    $driverName = '{b3f8fa53-0004-438e-9003-51a46e139bfc},6'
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

    function Get-Cable {
        Get-ChildItem "$devices\Render", "$devices\Capture" | ForEach-Object {
            $names = Get-ItemProperty "$($_.PSPath)\Properties"
            $state = $states[$_.GetValue('DeviceState')]
            if ($state -and $names.$driverName -eq 'VB-Audio Virtual Cable') { "$($names.$deviceName): $state" }
        } | Sort-Object
    }

    function Get-Trace {
        $places | Where-Object { Test-Path $_ }
        'AdzerSound' -in (Get-Item $autostart -ErrorAction Ignore).Property
        (Get-NetFirewallRule -DisplayName AdzerSound -ErrorAction Ignore).DisplayName
        (Get-Process AdzerSound -ErrorAction Ignore).Name
        Get-Cable
    }

    function Set-Receiver {
        [Microsoft.Win32.Registry]::SetValue($memory, 'Name', 'Living room')
        [Microsoft.Win32.Registry]::SetValue($memory, 'Places', [string[]]@('http://127.0.0.1:9/'))
        New-ItemProperty $settings Receiver -Value 'uuid:none' -Force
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

    Start-Service Audiosrv
}

Describe 'a computer without VB-CABLE' {
    BeforeAll { $before = @(Get-Trace) }

    It 'gets the program and VB-CABLE' {
        Invoke-Setup $setup '/S' | Should -Be 0
        Get-Cable | Should -Be 'CABLE In 16ch: off', 'CABLE Input: on', 'CABLE Output: off'
        $menu | Should -Exist
        (Get-NetFirewallRule -DisplayName AdzerSound).Enabled | Should -Be 'True'
        Wait-Until { (Get-ItemProperty $autostart -ErrorAction Ignore).AdzerSound -eq "`"$program`"" }
        (Get-Process AdzerSound).Path | Should -Be $program
    }

    It 'gives the sound of Windows to the program' {
        New-Tone "$TestDrive\tone.wav"
        $player = [Media.SoundPlayer]::new("$TestDrive\tone.wav")
        $player.PlayLooping()
        Start-Process $program 'listen 4' -RedirectStandardOutput "$TestDrive\report.txt" -Wait
        $player.Stop()
        $report = Get-Content "$TestDrive\report.txt" -Raw
        $report -match 'kHz (-?\w+)' | Should -BeTrue
        [double]$Matches[1] | Should -BeGreaterThan -40 -Because $report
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

    It 'is as before after removal' {
        Uninstall-Program
        Get-Trace | Should -Be $before
    }
}

Describe 'a computer with its own VB-CABLE' {
    BeforeAll {
        7z x $setup "-o$TestDrive\setup" '-ir!cable' | Out-Null
        $cable = Get-ChildItem "$TestDrive\setup" -Recurse -Filter VBCABLE_Setup_x64.exe
        Invoke-Setup $cable.FullName '-i -h'
        Wait-Until { Get-Cable }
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

    It 'keeps VB-CABLE as it was after removal' {
        $before | Should -Contain 'CABLE Output: on'
        Uninstall-Program
        Get-Trace | Should -Be $before
    }
}
