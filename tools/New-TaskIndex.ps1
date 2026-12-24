# Updates docs/tasks/README.md from the task records.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools/New-TaskIndex.ps1 [-Refresh T123,T124] [-All]
# A row that is already in the index is kept, because many were written by hand.
# A record without a row gets one from its title and verdict. -Refresh rewrites the
# rows of the records named; -All rewrites every row and drops the handwritten text.
param([string[]]$Refresh = @(), [switch]$All)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$tasksDir = Join-Path $repo 'docs/tasks'
$outPath = Join-Path $tasksDir 'README.md'

function Get-VerdictText([string[]]$lines) {
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\**Verdict\b') {
            return (($lines[$i] -replace '^\**Verdict\b\**:?\**\s*', '') -replace '\*\*', '').Trim()
        }
        if ($lines[$i] -match '^#+\s*Verdict') {
            for ($j = $i + 1; $j -lt $lines.Count; $j++) {
                if ($lines[$j].Trim() -ne '' -and $lines[$j] -notmatch '^#') {
                    return ($lines[$j] -replace '\*\*', '').Trim()
                }
            }
        }
    }
    return ''
}

function Get-VerdictSummary([string[]]$lines) {
    $text = Get-VerdictText $lines
    if (-not $text) { return 'No verdict recorded; read the record.' }
    $sentences = @([regex]::Matches($text, '[^.]*\.(?=\s|$)') | ForEach-Object { $_.Value.Trim() })
    $summary = if ($sentences.Count -gt 0) { ($sentences | Select-Object -First 2) -join ' ' } else { $text }
    if ($summary.Length -gt 220) { $summary = $summary.Substring(0, 217) + '...' }
    return $summary -replace '\|', '\|'
}

# With -File, a comma list arrives as one string.
$Refresh = @($Refresh | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() })
$kept = @{}
if (Test-Path -LiteralPath $outPath) {
    foreach ($line in Get-Content -LiteralPath $outPath -Encoding UTF8) {
        if ($line -match '^\| \[(T\w+)\]\(([^)]+)\) \|') {
            if (-not $kept[$Matches[2]]) { $kept[$Matches[2]] = [ordered]@{} }
            $kept[$Matches[2]][$Matches[1]] = $line
        }
    }
}

function New-Row([string]$id, [string]$name, [string]$row) {
    [pscustomobject]@{ Number = [int]([regex]::Match($id, '\d+').Value); Id = $id; Name = $name; Row = $row }
}

$records = foreach ($file in Get-ChildItem -LiteralPath $tasksDir -Filter 'T*.md') {
    $lines = @(Get-Content -LiteralPath $file.FullName -Encoding UTF8)
    $heading = $lines | Where-Object { $_ -like '# *' } | Select-Object -First 1
    if ($heading -notmatch '^# (T\w+)(?: appendix)?(?: \S|:) (.+)$') { throw "Unexpected heading in $($file.Name)" }
    $id = $Matches[1]
    $title = ($Matches[2] -replace '\|', '\|')
    $rows = if ($kept[$file.Name]) { $kept[$file.Name] } else { [ordered]@{} }
    if (-not $rows.Contains($id) -or $All -or $Refresh -contains $id) {
        New-Row $id $file.Name "| [$id]($($file.Name)) | $title | $(Get-VerdictSummary $lines) |"
    } else {
        New-Row $id $file.Name $rows[$id]
    }
    # Some records cover several IDs, each with its own row.
    foreach ($other in $rows.Keys) {
        if ($other -ne $id) { New-Row $other $file.Name $rows[$other] }
    }
}
$groups = @($records | Sort-Object Number, { $_.Id.ToLowerInvariant() }, { $_.Name.ToLowerInvariant() } | Group-Object { [math]::Floor($_.Number / 100) })

$jump = @()
$sections = @()
foreach ($group in $groups) {
    $first = $group.Group[0].Number
    $from = 'T{0:d3}' -f [int]([math]::Floor($first / 100) * 100)
    $to = 'T{0:d3}' -f [int]([math]::Floor($first / 100) * 100 + 99)
    $jump += "[$from](#$($from.ToLower())-to-$($to.ToLower()))"
    $sections += @('', "## $from to $to", '', '| ID | Title | Verdict |', '|---|---|---|') + @($group.Group | ForEach-Object { $_.Row })
}

$content = @(
    '<h1 align="center">Task records</h1>'
    ''
    '<p align="center">'
    '  <b>One record for each piece of work, with what was done, how it was checked and the verdict.</b>'
    '</p>'
    ''
    '<p align="center">'
    '  <a href="../../README.md">README</a> &middot;'
    '  <a href="../README.md">Documentation</a> &middot;'
    '  <a href="../folder-guide.md">Folder guide</a> &middot;'
    '  <a href="../CURRENT-STATE.md">Current state</a> &middot;'
    '  <a href="../milestones.md">Roadmap</a>'
    '</p>'
    ''
    '> [!NOTE]'
    '> Run `tools/New-TaskIndex.ps1` after adding a record, and with `-Refresh T123` after changing one. It keeps the rows already here.'
    ''
    'The verdict column sums up each record''s `Verdict`. Gate and owner are stated at the top of each record.'
    ''
    'Records through T128 retain historical commands and paths. See [the folder guide](../folder-guide.md#names-used-by-older-records) for current equivalents.'
    ''
    "**Jump to:** $($jump -join ' | ')"
) + $sections

[IO.File]::WriteAllText($outPath, (($content -join "`n") + "`n"), [Text.UTF8Encoding]::new($false))
Write-Output "Wrote $(@($records).Count) rows to $outPath"
