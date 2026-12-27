# Exercise the real S-key playback timer. There is no externally paced key
# loop and no timeBeginPeriod call. Timestamps come from submitted previews.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(2,120)][int]$Seconds=10,
    [ValidateNotNullOrEmpty()][ValidateSet('3','6','12')][int[]]$Rates=@(3,6,12),
    [switch]$Compare,
    [switch]$Analyze,
    [switch]$Stall
)
if($Stall -and ($Rates.Count -ne 1 -or $Rates[0] -ne 12)) {throw 'Stall requires -Rates 12 and a disk-bench build'}
. (Join-Path $PSScriptRoot 'bench-common.ps1')

function Wait-PlaybackState([string]$Pattern) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        if ($child.HasExited) {throw 'Playback window closed'}
        Start-Sleep -Milliseconds 15
        $state=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
        if ($state -match $Pattern) {return}
    } while ($clock.Elapsed.TotalSeconds -lt 5)
    throw "Playback state mismatch ($state)"
}

Invoke-XuanBenchmark $Album $Binary {
    $summary=foreach ($rate in ($Rates | Select-Object -Unique)) {
        $pace=switch($rate) {3 {'Slow'} 6 {'Normal'} 12 {'Fast'}}
        $theme=if($Compare){'Dark'}else{'Light'}
        $env:LOCALAPPDATA="$root\local-$rate"
        $profileDir=New-Item -ItemType Directory -Path "$env:LOCALAPPDATA\Xuan\PhotoBrowser" -Force
        @{pace=$pace;theme=$theme} | ConvertTo-Json | Set-Content -LiteralPath "$profileDir\preferences.json" -Encoding ASCII
        $handle=$null
        $originalStall=$env:XUAN_STALL_TEST
        try {
            $env:XUAN_STALL_TEST=if($Stall){'1'}else{$null}
            $child=$desktop.StartViewer($exe,$source)
        } finally {
            $env:XUAN_STALL_TEST=$originalStall
        }
        $handle=[XuanNativeTests.Window]::new($child.Id,$desktop.DangerousGetHandle())
        $csv=Join-Path $root "$tag-presentation-$($child.Id).csv"
        $log=Join-Path $root "$tag-actions-$($child.Id).log"
        Show-XuanTestWindow
        Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
        $n=$rate*$Seconds
        $state=Read-XuanLog $log
        if ($state -notmatch 'folders=1 count=(\d+) grid=false' -or [int]$Matches[1] -le ($n+2)) {
            throw 'Use a larger album or shorten the playback time'
        }
        if ($Compare) {
            $pin=[int]$Matches[1]-2
            $handle.Key(35)
            $handle.Key(67)
            $handle.Key(36)
            Wait-PlaybackState "pos=0 .*compare=true pin=Some\($pin\)"
        }
        Start-Sleep -Milliseconds 1100
        if($Analyze){
            Start-XuanSweep
            $startOffset=(Read-XuanLog $log).Length
        }
        $handle.Key(83)
        Wait-PlaybackState "scan=true speed=$rate\b"
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $inspectAt=1000
        while ((Read-XuanLog $csv) -notmatch "(?m)^$n,(Fast|Fit|Full),") {
            if ($clock.ElapsedMilliseconds -ge $inspectAt) {
                $inspectAt+=1000
                $state=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
                if ($state -match 'pos=(\d+) .*scan=false' -and [int]$Matches[1] -lt $n) {
                    throw "Playback paused at $($Matches[1]) before reaching $n"
                }
            }
            if ($clock.Elapsed.TotalSeconds -gt $Seconds*2+5 -or $child.HasExited) {
                throw "Failed to reach photo $n. Use a run of decodable photos and keep focus unchanged."
            }
            Start-Sleep -Milliseconds 15
        }
        if($Analyze){Write-Host (Get-XuanSweepRange $startOffset)}
        $handle.Key(27)
        Wait-PlaybackState "scan=false speed=$rate\b"
        Stop-XuanBenchmark

        if ($Stall -and (Read-XuanLog $log) -notmatch 'stall=true') {throw 'Stall did not run. Build with --features disk-bench'}
        # Ignore later refinements or subsequent paints of the same photo.
        $seen=@{}
        $lastId=0
        $times=@(foreach ($row in (Import-Csv -LiteralPath $csv)) {
            $id=[int]$row.id
            if ($id -lt 1 -or $id -gt $n -or $row.level -notmatch '^(Fast|Fit|Full)$' -or $seen[$id]) {continue}
            if ([long]$row.submitted_qpc -le 0) {throw 'This benchmark requires Xuan 1.3 or later'}
            if ($id -lt $lastId) {throw "Playback out of order at $id"}
            $lastId=$id
            $seen[$id]=$true
            [long]$row.submitted_qpc
        })
        if ($times.Count -lt 2) {throw 'Insufficient playback samples'}
        if ($Stall -and ($times.Count -ne $n -or $times[-1] -le $times[0])) {
            throw "Missed a delayed preview ($($times.Count)/$n)"
        }
        $ticks=[Diagnostics.Stopwatch]::Frequency
        $gaps=for ($i=1;$i -lt $times.Count;$i++) {
            1000.0*($times[$i]-$times[$i-1])/$ticks
        }
        $stats=Measure-XuanDistribution 'Preview interval (ms)' $gaps
        $errors=foreach ($gap in $gaps) { [math]::Abs($gap-1000.0/$rate) }
        $errorStats=Measure-XuanDistribution 'Absolute interval error (ms)' $errors
        [PSCustomObject]@{
            TargetHz=$rate; Submitted=$times.Count; Requested=$n
            EffectiveHz=[math]::Round(($times.Count-1)*$ticks/($times[-1]-$times[0]),3)
            MedianMs=$stats.Median; P95Ms=[math]::Round($stats.P95,2); MaxMs=[math]::Round($stats.Max,2)
            P95AbsErrorMs=[math]::Round($errorStats.P95,2)
            GapsOver1p5x=@($gaps | Where-Object {$_ -gt 1500/$rate}).Count
        }
    }
    $summary | Export-Csv -NoTypeInformation -LiteralPath "$root\playback.csv"
    $summary | Format-Table -AutoSize
}
