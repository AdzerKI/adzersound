param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Folder, [int]$Seconds = 120)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -Namespace AdzerSound -Name Screen -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, int[] sides);
[DllImport("user32.dll")] public static extern bool RedrawWindow(IntPtr window, IntPtr part, IntPtr region, uint flags);
[DllImport("dwmapi.dll")] public static extern int DwmFlush();
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr canvas, uint flags);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr sender, IntPtr control);
'@
$perMonitor = [IntPtr]-4
$wholeNow = 0x0185
$fullContent = 2
$command = 0x0111
$next = 1
$kind = [Windows.Automation.AutomationElement]
$tree = [Windows.Automation.TreeScope]::Descendants
$every = [Windows.Automation.Condition]::TrueCondition

function Read-Page {
    $run.Refresh()
    if ($run.HasExited -or $run.MainWindowHandle -eq [IntPtr]::Zero) { return }
    $parts = @($kind::FromHandle($run.MainWindowHandle).FindAll($tree, $every))
    $button = $parts | Where-Object { $_.Current.AutomationId -eq "$next" -and $_.Current.IsEnabled } | Select-Object -First 1
    if ($button) {
        [pscustomobject]@{
            Button = [IntPtr]$button.Current.NativeWindowHandle
            Text   = @($parts | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
        }
    }
}

function Save-Window([string]$path) {
    $sides = [int[]]::new(4)
    [void][AdzerSound.Screen]::GetWindowRect($run.MainWindowHandle, $sides)
    $image = [Drawing.Bitmap]::new($sides[2] - $sides[0], $sides[3] - $sides[1])
    $pen = [Drawing.Graphics]::FromImage($image)
    $canvas = $pen.GetHdc()
    [void][AdzerSound.Screen]::RedrawWindow($run.MainWindowHandle, [IntPtr]::Zero, [IntPtr]::Zero, $wholeNow)
    [void][AdzerSound.Screen]::DwmFlush()
    [void][AdzerSound.Screen]::PrintWindow($run.MainWindowHandle, $canvas, $fullContent)
    $pen.ReleaseHdc($canvas)
    $image.Save($path, [Drawing.Imaging.ImageFormat]::Png)
}

[void][AdzerSound.Screen]::SetThreadDpiAwarenessContext($perMonitor)
$run = Start-Process $Setup -PassThru
$limit = (Get-Date).AddSeconds($Seconds)
$last = $passed = $null
$count = 0
while (-not $run.HasExited) {
    if ((Get-Date) -gt $limit) { throw "the windows do not end in $Seconds s: $last" }
    Start-Sleep -Milliseconds 300
    $page = Read-Page
    $before, $last = $last, "$($page.Text)"
    if (-not $page -or $last -eq $passed -or $last -ne $before) { continue }
    $passed = $last
    $count++
    Save-Window (Join-Path $Folder "$count.png")
    $page.Text -join "`n"
    [void][AdzerSound.Screen]::PostMessage($run.MainWindowHandle, $command, [IntPtr]$next, $page.Button)
}
