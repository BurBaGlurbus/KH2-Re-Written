# Progress bars for a Cargo build run from a console window. Dot-source this
# file, then call Invoke-CargoWithProgress with Cargo's arguments (they must
# ask for JSON messages on standard output; the function reads them to know
# when each crate is done).
#
# While Cargo runs, the bottom of the console shows one line for each crate
# being compiled now, with its own bar, and one line for the whole build:
#
#    Compiling visual v0.1.0 [=========>              ] 0:12 of about 0:31
#    Compiling main v0.1.0   [=>                      ] 0:02 of about 2:10
#     Building whole build   [======================> ] 495/498, 0:44
#
# Cargo does not say how far a crate is, so a crate's bar is the time it has
# taken against the time the same steps took the last time they were
# compiled. A package is built in steps (its build script, its library, its
# program); the time of each is kept on its own, so a build that only links
# the program again is not measured against one that compiled the library
# too. Those times, and the number of steps in the whole build, are kept in
# the history file the caller names. A crate with no time on record yet gets
# a moving marker and its time so far. Each finished crate leaves one line
# behind ("Compiled visual v0.1.0 in 31.2s"); warnings and errors are printed
# as Cargo wrote them.
#
# The function returns nothing when the bars cannot be drawn (the output is
# redirected, or the console does not take escape sequences); the caller then
# runs Cargo the plain way.

function Format-CargoClock([double]$seconds) {
    $whole = [int][Math]::Floor($seconds)
    return '{0}:{1:00}' -f [int][Math]::Floor($whole / 60), ($whole % 60)
}

function Format-CargoSpan([double]$seconds) {
    if ($seconds -lt 60) {
        return $seconds.ToString('0.0', [Globalization.CultureInfo]::InvariantCulture) + 's'
    }
    $whole = [int][Math]::Floor($seconds)
    return '{0}m {1:00}s' -f [int][Math]::Floor($whole / 60), ($whole % 60)
}

function Format-CargoBar([double]$fraction, [int]$width) {
    $filled = [int][Math]::Floor($fraction * $width)
    if ($filled -ge $width) { return '[' + ('=' * $width) + ']' }
    if ($filled -lt 0) { $filled = 0 }
    return '[' + ('=' * $filled) + '>' + (' ' * ($width - $filled - 1)) + ']'
}

# The bar of a crate with no time on record: a marker that goes back and forth.
function Format-CargoBusyBar([double]$seconds, [int]$width) {
    $span = $width - 3
    $step = ([int][Math]::Floor($seconds * 8)) % (2 * $span)
    if ($step -gt $span) { $step = 2 * $span - $step }
    return '[' + (' ' * $step) + '<=>' + (' ' * ($span - $step)) + ']'
}

# "name version" from a package id in Cargo's JSON messages, the same two
# words Cargo prints after "Compiling".
function Get-CargoPackageKey([string]$id) {
    if ($id -match '^(\S+) (\S+) \(') { return "$($Matches[1]) $($Matches[2])" }
    $hash = $id.LastIndexOf('#')
    if ($hash -lt 0) { return $id }
    $spec = $id.Substring($hash + 1)
    $at = $spec.LastIndexOf('@')
    if ($at -ge 0) { return "$($spec.Substring(0, $at)) $($spec.Substring($at + 1))" }
    $location = $id.Substring(0, $hash) -replace '\?.*$', ''
    $name = ($location.TrimEnd('/') -split '/')[-1] -replace '\.git$', ''
    return "$name $spec"
}

# Turns on escape sequences for the console behind standard error. Returns
# what is needed to put the console back, or nothing when there is no such
# console.
function Enable-CargoProgressConsole {
    try {
        if ([Console]::IsErrorRedirected) { return $null }
        if (-not ('Kh2rwBuild.ConsoleMode' -as [type])) {
            Add-Type -Namespace Kh2rwBuild -Name ConsoleMode -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern System.IntPtr GetStdHandle(int handle);
[DllImport("kernel32.dll")] public static extern bool GetConsoleMode(System.IntPtr handle, out uint mode);
[DllImport("kernel32.dll")] public static extern bool SetConsoleMode(System.IntPtr handle, uint mode);
'@
        }
        $handle = [Kh2rwBuild.ConsoleMode]::GetStdHandle(-12)
        [uint32]$mode = 0
        if (-not [Kh2rwBuild.ConsoleMode]::GetConsoleMode($handle, [ref]$mode)) { return $null }
        # 4 = ENABLE_VIRTUAL_TERMINAL_PROCESSING
        if (-not [Kh2rwBuild.ConsoleMode]::SetConsoleMode($handle, [uint32]($mode -bor 4))) { return $null }
        return @{ Handle = $handle; Mode = $mode; Encoding = [Console]::OutputEncoding }
    } catch {
        return $null
    }
}

function Invoke-CargoWithProgress {
    param(
        [Parameter(Mandatory = $true)][string[]]$Arguments,
        [Parameter(Mandatory = $true)][string]$HistoryPath
    )

    $console = Enable-CargoProgressConsole
    if (-not $console) { return $null }

    $esc = [string][char]27
    $green = "$esc[1;32m"
    $cyan = "$esc[1;36m"
    $plainText = "$esc[0m"

    # The last build's numbers: steps in the whole build, and for each
    # package the number of its steps and the seconds each of its compiled
    # outputs took when it was last compiled (0 = never timed).
    $historyTotal = 0
    $historyUnits = @{}
    $historySteps = @{}
    try {
        if (Test-Path -LiteralPath $HistoryPath) {
            $saved = Get-Content -LiteralPath $HistoryPath -Raw | ConvertFrom-Json
            $historyTotal = [int]$saved.total
            foreach ($entry in $saved.packages.PSObject.Properties) {
                $historyUnits[$entry.Name] = [int]$entry.Value[0]
                $historySteps[$entry.Name] = [double[]]@($entry.Value[1])
            }
        }
    } catch {
        $historyTotal = 0
        $historyUnits = @{}
        $historySteps = @{}
    }

    $clock = [Diagnostics.Stopwatch]::StartNew()
    $active = New-Object Collections.Specialized.OrderedDictionary
    $counts = @{}
    $primaryDone = @{}
    $artifactCounts = @{}
    $newSteps = @{}
    $lines = New-Object Collections.Generic.List[string]
    $closing = New-Object Collections.Generic.List[string]
    $state = @{ Done = 0; Drawn = 0; LastDraw = -1.0 }

    # Prints the lines that stay ($scroll), then the bars under them. The
    # cursor rests on the line below the bars, so the next call goes up by
    # the number of bar lines and writes over them.
    $draw = {
        param($scroll, [bool]$last)
        $width = 80
        $height = 25
        try {
            $width = [Math]::Min([Console]::BufferWidth, [Console]::WindowWidth)
            $height = [Console]::WindowHeight
        } catch { }
        $room = [Math]::Max(40, $width - 1) - 13
        $now = $clock.Elapsed.TotalSeconds
        $out = New-Object Text.StringBuilder
        if ($state.Drawn -gt 0) { [void]$out.Append("$esc[$($state.Drawn)A") }
        [void]$out.Append("`r")
        if ($scroll.Count -gt 0 -or $last) {
            [void]$out.Append("$esc[J")
            foreach ($text in $scroll) { [void]$out.Append($text).Append("$plainText`r`n") }
        }
        $rows = 0
        if (-not $last) {
            $keys = @($active.Keys)
            $take = [Math]::Max(1, [Math]::Min(12, $height - 4))
            $shown = $keys
            if ($keys.Count -gt $take) {
                $shown = @()
                if ($take -gt 1) { $shown = @($keys[0..($take - 2)]) }
            }
            $hidden = $keys.Count - $shown.Count
            $wholeName = 'whole build'
            $nameWidth = $wholeName.Length
            foreach ($key in $shown) { $nameWidth = [Math]::Max($nameWidth, $active[$key].Name.Length) }
            $nameWidth = [Math]::Min($nameWidth, 32)
            $barWidth = [Math]::Max(10, [Math]::Min(24, $room - $nameWidth - 24))
            foreach ($key in $shown) {
                $crate = $active[$key]
                $elapsed = $now - $crate.Start
                $name = $crate.Name
                if ($name.Length -gt $nameWidth) { $name = $name.Substring(0, $nameWidth) }
                # What is left of the package: the outputs after the ones
                # that have arrived.
                $seen = [int]$artifactCounts[$key]
                $steps = $crate.Steps
                $expected = 0.0
                if ($steps -and $seen -lt $steps.Count -and $steps[$seen] -gt 0) {
                    $expected = $crate.Anchor - $crate.Start
                    for ($index = $seen; $index -lt $steps.Count; $index++) { $expected += $steps[$index] }
                }
                if ($expected -gt 0) {
                    $bar = Format-CargoBar ([Math]::Min($elapsed / $expected, 0.99)) $barWidth
                    $note = "$(Format-CargoClock $elapsed) of about $(Format-CargoClock $expected)"
                } else {
                    $bar = Format-CargoBusyBar $elapsed $barWidth
                    $note = Format-CargoClock $elapsed
                }
                $text = $name.PadRight($nameWidth) + ' ' + $bar + ' ' + $note
                if ($text.Length -gt $room) { $text = $text.Substring(0, $room) }
                [void]$out.Append("$green   Compiling$plainText ").Append($text).Append("$esc[K`r`n")
                $rows++
            }
            if ($hidden -gt 0) {
                [void]$out.Append("             and $hidden more$esc[K`r`n")
                $rows++
            }
            if ($historyTotal -gt 0) {
                $total = [Math]::Max($historyTotal, $state.Done + $active.Count)
                $bar = Format-CargoBar ($state.Done / $total) $barWidth
                $note = "$($state.Done)/$total, $(Format-CargoClock $now)"
            } else {
                # A first build: the number of steps is not known yet.
                $bar = Format-CargoBusyBar $now $barWidth
                $note = "$($state.Done) done, $(Format-CargoClock $now)"
            }
            $text = $wholeName.PadRight($nameWidth) + ' ' + $bar + ' ' + $note
            if ($text.Length -gt $room) { $text = $text.Substring(0, $room) }
            [void]$out.Append("$cyan    Building$plainText ").Append($text).Append("$esc[K`r`n")
            $rows++
            [void]$out.Append("$esc[J")
        }
        [Console]::Error.Write($out.ToString())
        $state.Drawn = $rows
        $state.LastDraw = $now
    }

    $process = $null
    $exitCode = 1
    try {
        # Cargo's messages may hold characters the console's own code page
        # lacks.
        try { [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false } catch { }
        [Console]::Error.Write("$esc[?25l")

        $start = New-Object Diagnostics.ProcessStartInfo
        $start.FileName = (Get-Command cargo -CommandType Application | Select-Object -First 1).Source
        $start.Arguments = (@($Arguments) + @('--color', 'always') | ForEach-Object {
                if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
            }) -join ' '
        $start.WorkingDirectory = (Get-Location).ProviderPath
        $start.UseShellExecute = $false
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $start.StandardOutputEncoding = New-Object Text.UTF8Encoding $false
        $start.StandardErrorEncoding = New-Object Text.UTF8Encoding $false
        $process = [Diagnostics.Process]::Start($start)

        $outTask = $process.StandardOutput.ReadLineAsync()
        $errTask = $process.StandardError.ReadLineAsync()
        while ($outTask -or $errTask) {
            $waiting = @($outTask, $errTask | Where-Object { $_ })
            [void][Threading.Tasks.Task]::WaitAny([Threading.Tasks.Task[]]$waiting, 100)
            $scroll = New-Object Collections.Generic.List[string]

            # Standard error first: Cargo names a crate there before the
            # crate's results arrive on standard output.
            $taken = 0
            while ($errTask -and $errTask.IsCompleted -and $taken -lt 500) {
                $taken++
                $line = $errTask.Result
                if ($null -eq $line) { $errTask = $null; break }
                $errTask = $process.StandardError.ReadLineAsync()
                $plain = $line -replace "$esc\[[0-9;]*[A-Za-z]", ''
                if ($plain -match '^\s*Compiling (\S+) v(\S+)') {
                    $key = "$($Matches[1]) $($Matches[2])"
                    $name = "$($Matches[1]) v$($Matches[2])"
                    $expectedUnits = $historyUnits[$key]
                    $complete = if ($expectedUnits) { $counts[$key] -ge $expectedUnits } else { $primaryDone.ContainsKey($key) }
                    if ($complete) {
                        # Its results were read before its name.
                        $scroll.Add("$green    Compiled$plainText $name")
                    } elseif (-not $active.Contains($key)) {
                        $started = $clock.Elapsed.TotalSeconds
                        $active[$key] = @{
                            Name   = $name
                            Start  = $started
                            Anchor = $started
                            Steps  = $historySteps[$key]
                        }
                    }
                } elseif ($plain -match '^\s*Finished ') {
                    # Kept for the end: the last crate's results may still be
                    # on their way on standard output.
                    $closing.Add($line)
                } else {
                    $scroll.Add($line)
                }
            }

            $taken = 0
            while ($outTask -and $outTask.IsCompleted -and $taken -lt 500) {
                $taken++
                $line = $outTask.Result
                if ($null -eq $line) { $outTask = $null; break }
                $outTask = $process.StandardOutput.ReadLineAsync()
                $lines.Add($line)
                $isArtifact = $line.Contains('"reason":"compiler-artifact"')
                if (-not $isArtifact -and -not $line.Contains('"reason":"build-script-executed"')) { continue }
                if ($line -notmatch '"package_id":"((?:[^"\\]|\\.)*)"') { continue }
                $key = Get-CargoPackageKey $Matches[1]
                $state.Done++
                $counts[$key] = [int]$counts[$key] + 1
                $fresh = $line.Contains('"fresh":true')
                if ($isArtifact) {
                    $index = [int]$artifactCounts[$key]
                    $artifactCounts[$key] = $index + 1
                    if ($active.Contains($key)) {
                        # The time of this output runs from the package's
                        # output before it.
                        $crate = $active[$key]
                        $arrived = $clock.Elapsed.TotalSeconds
                        if (-not $fresh) {
                            if (-not $newSteps.ContainsKey($key)) { $newSteps[$key] = @{} }
                            $newSteps[$key][$index] = $arrived - $crate.Anchor
                        }
                        $crate.Anchor = $arrived
                    }
                }
                # A build script is a step of its package, not the package.
                $primary = $isArtifact -and -not $fresh -and -not $line.Contains('"kind":["custom-build"]')
                if ($primary) { $primaryDone[$key] = $true }
                if (-not $active.Contains($key)) { continue }
                $expectedUnits = $historyUnits[$key]
                $complete = if ($expectedUnits) { $counts[$key] -ge $expectedUnits } else { $primary }
                if ($complete) {
                    $crate = $active[$key]
                    $seconds = $clock.Elapsed.TotalSeconds - $crate.Start
                    $scroll.Add("$green    Compiled$plainText $($crate.Name) in $(Format-CargoSpan $seconds)")
                    $active.Remove($key)
                }
            }

            if ($scroll.Count -gt 0 -or ($clock.Elapsed.TotalSeconds - $state.LastDraw) -ge 0.1) {
                & $draw $scroll $false
            }
        }
        $process.WaitForExit()
        $exitCode = $process.ExitCode
        & $draw $closing $true

        # Keep the numbers for the next build. The steps are only known to be
        # whole after a build that succeeded.
        try {
            if ($exitCode -eq 0) {
                $historyTotal = $state.Done
                $historyUnits = $counts
                foreach ($key in @($historySteps.Keys)) {
                    if (-not $counts.ContainsKey($key)) { $historySteps.Remove($key) }
                }
            }
            foreach ($key in $newSteps.Keys) {
                $merged = New-Object Collections.Generic.List[double]
                if ($historySteps.ContainsKey($key)) {
                    foreach ($value in $historySteps[$key]) { $merged.Add([double]$value) }
                }
                foreach ($index in $newSteps[$key].Keys) {
                    while ($merged.Count -le $index) { $merged.Add(0) }
                    $merged[$index] = [Math]::Max(0.01, [Math]::Round([double]$newSteps[$key][$index], 2))
                }
                $historySteps[$key] = $merged.ToArray()
            }
            $packages = @{}
            foreach ($key in @($historyUnits.Keys) + @($historySteps.Keys)) {
                if ($packages.ContainsKey($key)) { continue }
                $steps = [double[]]@()
                if ($historySteps.ContainsKey($key) -and $historySteps[$key]) { $steps = [double[]]$historySteps[$key] }
                $packages[$key] = @([int]$historyUnits[$key], $steps)
            }
            $folder = Split-Path $HistoryPath -Parent
            if ($folder -and -not (Test-Path -LiteralPath $folder)) {
                [void](New-Item -ItemType Directory -Path $folder -Force)
            }
            @{ total = $historyTotal; packages = $packages } | ConvertTo-Json -Depth 4 -Compress |
                Set-Content -LiteralPath $HistoryPath -Encoding UTF8
        } catch { }
    } finally {
        if ($process -and -not $process.HasExited) {
            try { $process.Kill() } catch { }
        }
        try { [Console]::Error.Write("$esc[?25h") } catch { }
        try { [Console]::OutputEncoding = $console.Encoding } catch { }
        try { [void][Kh2rwBuild.ConsoleMode]::SetConsoleMode($console.Handle, $console.Mode) } catch { }
    }
    return @{ ExitCode = $exitCode; Lines = $lines.ToArray() }
}
