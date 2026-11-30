<#
.SYNOPSIS
Samples a running mono.notepad or Windows Notepad process during a manual benchmark.
.EXAMPLE
.\Measure-NotepadMemory.ps1 -ProcessId 1234 -Label "Phase 03.1" -CsvPath phase-03.1.csv
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateRange(1, 2147483647)]
    [int]$ProcessId,

    [Parameter(Mandatory = $true)]
    [string]$Label,

    [ValidateRange(4, 120)]
    [int]$Seconds = 12,

    [string]$CsvPath
)

$ErrorActionPreference = 'Stop'
$process = Get-Process -Id $ProcessId
$startTime = $process.StartTime

$stages = [ordered]@{
    'Empty'        = 'Leave an empty document idle.'
    'Open'         = 'Switch to the editor and open sample-plain-5mb.txt during the sampling window.'
    'Settled'      = 'Leave the file open and the editor idle.'
    'Scrolled'     = 'Drag the vertical scrollbar slowly from top to bottom and back.'
    'Find'         = 'Open Find and enter sample.'
    'Find closed'  = 'Dismiss Find.'
    'Edited'       = 'With focus in the document, press Ctrl+Home and type x.'
    'Undone'       = 'Undo the single edit with Ctrl+Z.'
    'Closed'       = 'Close the document and leave the editor process running with a blank tab.'
    'Repeated'     = 'Open and close the same document again and leave a blank tab.'
    'Idle again'   = 'Leave the empty editor idle.'
}

Write-Host "Measuring $($process.ProcessName) (PID $ProcessId) as $Label."
Write-Host "Each sampling window lasts $Seconds seconds. Use a consistent window size and focus state."
$results = foreach ($stage in $stages.GetEnumerator()) {
    Write-Host ""
    Write-Host "$($stage.Key) | $($stage.Value)"
    $null = Read-Host 'Press Enter to start sampling'
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $peak = [long]0
    $peakPrivate = [long]0
    $cpuStart = $process.TotalProcessorTime.TotalMilliseconds
    do {
        $process.Refresh()
        if ($process.HasExited -or $process.StartTime -ne $startTime) {
            throw "The selected process exited. Keep a blank tab open after closing the test file."
        }
        $peak = [Math]::Max($peak, $process.WorkingSet64)
        $peakPrivate = [Math]::Max($peakPrivate, $process.PrivateMemorySize64)
        Start-Sleep -Milliseconds 100
    } while ($watch.Elapsed.TotalSeconds -lt $Seconds)

    $process.Refresh()
    $privateWorkingSet = $null
    try {
        $counter = Get-CimInstance -ClassName Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $ProcessId"
        if ($null -ne $counter -and $null -ne $counter.WorkingSetPrivate) {
            $privateWorkingSet = [long]$counter.WorkingSetPrivate
        }
    } catch {
        Write-Verbose "The private working set counter is unavailable for PID $ProcessId."
    }
    $row = [pscustomobject]@{
        Build                      = $Label
        Stage                      = $stage.Key
        Pid                        = $ProcessId
        SampleSeconds              = [Math]::Round($watch.Elapsed.TotalSeconds, 2)
        WorkingSetBytes            = $process.WorkingSet64
        PrivateWorkingSetBytes     = $privateWorkingSet
        PrivateBytes               = $process.PrivateMemorySize64
        SampledPeakWorkingSetBytes = $peak
        SampledPeakPrivateBytes    = $peakPrivate
        LifetimePeakWorkingSetBytes = $process.PeakWorkingSet64
        ProcessCpuMilliseconds     = [Math]::Round($process.TotalProcessorTime.TotalMilliseconds, 1)
        StageCpuMilliseconds       = [Math]::Round($process.TotalProcessorTime.TotalMilliseconds - $cpuStart, 1)
    }
    Write-Host ("Working set {0:N1} MiB | private {1:N1} MiB | peak {2:N1} MiB" -f ($row.WorkingSetBytes / 1MB), ($row.PrivateBytes / 1MB), ($row.SampledPeakWorkingSetBytes / 1MB))
    $row
}

if ($CsvPath) {
    $results | Export-Csv -LiteralPath $CsvPath -NoTypeInformation
}
$columns = 'Stage', 'WorkingSetBytes', 'PrivateWorkingSetBytes', 'PrivateBytes', 'SampledPeakWorkingSetBytes', 'LifetimePeakWorkingSetBytes', 'StageCpuMilliseconds'
$results | Format-Table -Property $columns -AutoSize
