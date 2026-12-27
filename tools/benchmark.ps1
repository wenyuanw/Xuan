# Read-only on source albums. Only navigation and zoom messages are sent,
# and only to the freshly launched, isolated benchmark process.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(0,10000)][int]$SettleMs=1100,
    [ValidateRange(1,15)][int]$Launches=7,
    [ValidateRange(1,10)][int]$Runs=3,
    [ValidateRange(1,1000)][int]$Frames=120,
    [ValidateRange(1,500)][int]$KeyDelayMs=31,
    [ValidateRange(1,100)][int]$Jumps=40
)
. (Join-Path $PSScriptRoot 'bench-common.ps1')
Invoke-XuanBenchmark $Album $Binary {
    $launch=@()
    $memory=@()
    for ($run=1;$run -le $Launches;$run++) {
        $env:LOCALAPPDATA=(New-Item -ItemType Directory -Path "$root\local-$run").FullName
        $handle=$null
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $child=Start-Process -FilePath $exe -ArgumentList ('"'+$source+'"') -WindowStyle Hidden -PassThru
        $handle=[XuanNativeTests.Window]::new($child.Id)
        $csv=Join-Path $root "$tag-presentation-$($child.Id).csv"
        $log=Join-Path $root "$tag-actions-$($child.Id).log"
        $handle.ShowBehind()
        Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
        $launch+=[math]::Round($timer.Elapsed.TotalMilliseconds,1)
        Start-Sleep -Milliseconds $SettleMs
        if ($run -ne $Launches) {Stop-XuanBenchmark}
    }
    Write-Output $handle.Size()
    Write-Output "New-process startup observations (ms) $($launch -join ', ')"
    $launch | Set-Content -LiteralPath "$root\launch-ms.txt"
    $summary=@(Measure-XuanDistribution 'Launch to first photo (external ms)' $launch)
    $state=Read-XuanLog $log
    if ($state -notmatch 'folders=1 count=(\d+) grid=false' -or [int]$Matches[1] -le ($Runs*$Frames+$Jumps*10)) {
        throw 'Use a larger album or reduce Runs, Frames and Jumps'
    }
    $memory+=Get-XuanMemory 'Initial single photo'
    $sequential=@()
    $cpuSeries=@()
    $rates=@()
    for ($j=0;$j -lt $Runs;$j++) {
        $begin=$j*$Frames
        $child.Refresh()
        $cpu=$child.TotalProcessorTime.TotalMilliseconds
        $tick=[Diagnostics.Stopwatch]::StartNew()
        for ($i=0;$i -lt $Frames;$i++) {
            $handle.Key(39)
            Start-Sleep -Milliseconds $KeyDelayMs
        }
        $tick.Stop()
        $child.Refresh()
        $cpuSeries+=[math]::Round(100*($child.TotalProcessorTime.TotalMilliseconds-$cpu)/$tick.Elapsed.TotalMilliseconds/[Environment]::ProcessorCount,1)
        $rates+=[math]::Round($Frames/$tick.Elapsed.TotalSeconds,2)
        Start-Sleep -Milliseconds 500
        $draws=@(Import-Csv -LiteralPath $csv | Where-Object {[int]$_.id -gt $begin -and [int]$_.id -le $begin+$Frames -and $_.level -eq 'Fast'})
        $sequential+=$draws
        Write-Output "Run $($j+1): $($draws.Count)/$Frames preview paints, $($rates[-1]) requests/s, process CPU $($cpuSeries[-1])% of machine"
        $memory+=Get-XuanMemory "After $($begin+$Frames) sequential inputs"
    }
    $sequential | Export-Csv -LiteralPath "$root\sequential.csv" -NoTypeInformation
    $summary+=Measure-XuanDistribution 'Sequential switch to Fast (ms)' $sequential.elapsed_ms
    $summary+=Measure-XuanDistribution 'Sequential draw only (ms)' $sequential.paint_ms
    $offset=$Runs*$Frames
    for ($i=1;$i -le $Jumps;$i++) {
        $handle.Key(34)
        Start-Sleep -Milliseconds 440
    }
    Start-Sleep -Milliseconds 530
    $jumpRows=@(Import-Csv -LiteralPath $csv|Where-Object {[int]$_.id -gt $offset -and [int]$_.id -le $offset+$Jumps*10})
    $fast=@($jumpRows|Where-Object {$_.level -eq 'Fast'})
    $fit=@($jumpRows|Where-Object {$_.level -eq 'Fit'})
    $summary+=Measure-XuanDistribution 'Jump 10 positions to Fast (ms)' $fast.elapsed_ms
    if($fit.Count) {$summary+=Measure-XuanDistribution 'Jump 10 positions to Fit (ms)' $fit.elapsed_ms}
    $memory+=Get-XuanMemory 'After jumps'
    $last=$offset+$Jumps*10
    $handle.Key(90)
    Wait-XuanFrame "(?m)^$last,Full,"
    Start-Sleep -Milliseconds 520
    $memory+=Get-XuanMemory '100% embedded preview'
    $handle.Key(90)
    Start-Sleep -Milliseconds 270
    $handle.Key(82)
    Wait-XuanFrame "(?m)^$last,(Sensor|SystemRaw),"
    $raw=Import-Csv -LiteralPath $csv | Where-Object {$_.level -in @('SystemRaw','Sensor')} | Select-Object -Last 1
    if($raw.level -eq 'Sensor' -and $raw.source -ne 'Sensor'){Write-Warning 'The native sensor path fell back to Windows'}
    Write-Output "R to $($raw.level) $($raw.elapsed_ms) ms"
    Start-Sleep -Milliseconds 820
    $memory+=Get-XuanMemory 'After sensor RAW'
    $handle.Key(82)
    $handle.Key(71)
    Start-Sleep -Milliseconds 1800
    $memory+=Get-XuanMemory 'Grid with warm photo cache'
    $child.Refresh()
    $cpu=$child.TotalProcessorTime.TotalMilliseconds
    $tick=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Milliseconds 5000
    $child.Refresh()
    $ms=$child.TotalProcessorTime.TotalMilliseconds-$cpu
    Write-Output "Idle, $([math]::Round($tick.Elapsed.TotalSeconds,2)) s: $ms CPU-ms, $([math]::Round(100*$ms/$tick.Elapsed.TotalMilliseconds/[Environment]::ProcessorCount,3))% of machine"
    $summary | Format-Table -AutoSize
    $memory | Format-Table -AutoSize
    $summary | Export-Csv -LiteralPath "$root\metrics.csv" -NoTypeInformation
    $memory | Export-Csv -LiteralPath "$root\usage.csv" -NoTypeInformation
}
