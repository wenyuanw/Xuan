# Fixed-rate, read-only paging benchmark. Runs in an isolated profile.
# The measured end is observation of a submitted frame, not physical scanout.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(1,120)][int]$Hz=30,
    [ValidateRange(2,50000)][int]$Frames=600,
    [ValidateRange(0,10000)][int]$SettleMs=1100,
    [switch]$Reverse,
    # Put a fixed reference outside the entire paging route.
    [switch]$Compare,
    [switch]$Light,
    [switch]$Dark,
    # Repeat 12 forward / 4 back continuously, with no pause at turns.
    [switch]$Backtrack,
    [switch]$DiskTest,
    [switch]$NoAhead,
    [ValidateRange(-1,5000)][int]$InterruptRawMs=-1,
    [switch]$Analyze,
    [switch]$SideButtons
)
if ($Light -and $Dark) {throw 'Choose either Light or Dark'}
if ($NoAhead -and !$DiskTest) {throw 'NoAhead requires DiskTest'}
$route=[int[]](0..$Frames)
$highest=$Frames
if($Backtrack) {
    $highest=0
    for($i=1;$i -le $Frames;$i++) {
        $step=if((($i-1)%16) -lt 12){1}else{-1}
        $route[$i]=$route[$i-1]+$step
        $highest=[math]::Max($highest,$route[$i])
    }
}
. (Join-Path $PSScriptRoot 'bench-common.ps1')
Invoke-XuanBenchmark $Album $Binary {
    $env:LOCALAPPDATA=$root
    $disk=$env:XUAN_DISK_BENCH
    $disable=$env:XUAN_NO_AHEAD
    try {
        $env:XUAN_DISK_BENCH=if($DiskTest){'1'}else{$null}
        $env:XUAN_NO_AHEAD=if($NoAhead){'1'}else{$null}
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $child=$desktop.StartViewer($exe,$source)
    } finally {
        $env:XUAN_DISK_BENCH=$disk
        $env:XUAN_NO_AHEAD=$disable
    }
    $handle=[XuanNativeTests.Window]::new($child.Id,$desktop.DangerousGetHandle())
    $csv=Join-Path $root "$tag-presentation-$($child.Id).csv"
    $log=Join-Path $root "$tag-actions-$($child.Id).log"
    Show-XuanTestWindow
    Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
    $launch=$timer.ElapsedMilliseconds
    Start-Sleep -Milliseconds $SettleMs
    if ((Read-XuanLog $log) -notmatch 'folders=1 count=(\d+) grid=false' -or [int]$Matches[1] -le $highest) {
        throw 'Use a larger album or reduce Frames'
    }
    $total=[int]$Matches[1]
    $theme=if($Light){'light=true '}elseif($Dark){'light=false '}else{''}
    if ($theme -and (Read-XuanLog $log) -notmatch $theme) { $handle.Key(76) }
    if ($Compare) {
        if ($total-2 -le $highest) { throw 'Compare needs two extra groups beyond the paging route' }
        $pin=$total-2
        $handle.Key(35)
        $handle.Key(67)
        $handle.Key(36)
    }
    if ($Compare -or $theme) {
        $ready=[Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 50
            $latest=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
            if ($latest -match 'pos=0 ' -and (!$Compare -or $latest.Contains("compare=true pin=Some($pin)")) -and $latest.Contains($theme)) { break }
            if ($ready.Elapsed.TotalSeconds -gt 8 -or $child.HasExited) {throw "Could not prepare paging mode ($latest)"}
        } while ($true)
        Start-Sleep -Milliseconds $SettleMs
        Write-Output "Compare=$Compare $theme"
    }
    if($DiskTest -and (Read-XuanLog $log) -notmatch 'unbuffered=\d+ fallback=\d+ forced=true') {throw 'DiskTest requires --features disk-bench with forced reads enabled'}
    Write-Output $handle.Size()
    if ($SideButtons) {Write-Output 'Input: mouse side buttons'} else {Write-Output 'Input: arrow keys'}
    if($Backtrack){Write-Output 'Backtrack 12/4. Only previews observed before the next key count.'}
    if($Analyze){Start-XuanSweep}
    $passes=@('Forward')
    if($Reverse) {$passes+='Reverse'}
    foreach($pass in $passes){
        if($pass -eq 'Reverse'){[array]::Reverse($route)}
        if($InterruptRawMs -ge 0){
            $handle.Key(82)
            if($InterruptRawMs -gt 0){Start-Sleep -Milliseconds $InterruptRawMs}
        }
        if($Analyze){$startOffset=(Read-XuanLog $log).Length}
        $child.Refresh()
        $cpu=$child.TotalProcessorTime.TotalMilliseconds
        $before=[XuanNativeTests.Window]::CpuSample()
        $data=$handle.Stream($csv,$route,$Hz,[bool]$Backtrack,[bool]$SideButtons)
        $after=[XuanNativeTests.Window]::CpuSample()
        $system=[math]::Round(100*(1-($after[0]-$before[0])/($after[1]-$before[1])),1)
        $child.Refresh()
        $duration=$data[2*$Frames-2]-$data[0]
        $rate=[math]::Round(($Frames-1)*1000/$duration,2)
        $util=[math]::Round(100*($child.TotalProcessorTime.TotalMilliseconds-$cpu)/($duration+250+1000/$Hz)/[Environment]::ProcessorCount,1)
        if($Analyze){Get-XuanSweepRange $startOffset}
        $rows=for($i=0;$i -lt $Frames;$i++){
            $delay=if($data[2*$i+1] -ge 0){ [math]::Round($data[2*$i+1]-$data[2*$i],3) }
            $id=$route[$i+1]
            $submitted=$data[2*$Frames+$i]
            $submitDelay=if($submitted -ge 0){[math]::Round($submitted-$data[2*$i],3)}
            [PSCustomObject]@{id=$id; request_ms=[math]::Round($data[2*$i],3); observed_ms=[math]::Round($data[2*$i+1],3); latency_ms=$delay; submit_latency_ms=$submitDelay}
        }
        # Retain timings for diagnosis even if the final position check fails.
        $rows | Export-Csv -NoTypeInformation -LiteralPath "$root\stream-$pass.csv"
        $valid=@($rows | Where-Object {$_.observed_ms -ge 0})
        $onTime=@($valid | Where-Object {$_.latency_ms -lt 1000/$Hz}).Count
        $state=Read-XuanLog $log
        if($DiskTest){
            $counts=[regex]::Matches($state,'unbuffered=(\d+) fallback=(\d+)')[-1]
            Write-Output "Cumulative ARW preview reads: $($counts.Value)"
            if ([int]$counts.Groups[1].Value -eq 0 -or [int]$counts.Groups[2].Value -ne 0) {
                throw 'Unbuffered preview read failed or not exercised. Check the file layout and device alignment.'
            }
        }
        # Keep late frames outside the timed sample. Confirm the eventual
        # selection separately when a busy GPU delays the last EndDraw.
        $check=[Diagnostics.Stopwatch]::StartNew()
        do {
            $final=[regex]::Matches($state,'pos=(\d+)')[-1].Groups[1].Value
            if([int]$final -eq $rows[-1].id){break}
            Start-Sleep -Milliseconds 25
            $state=Read-XuanLog $log
        } while (!$child.HasExited -and $check.ElapsedMilliseconds -lt 2000)
        if([int]$final -ne $rows[-1].id) {throw "Stopped at $final instead of $($rows[-1].id)"}
        if ($Compare -and !([regex]::Matches($state,'(?m)^state .*')[-1].Value.Contains("compare=true pin=Some($pin)"))) {
            throw "Reference changed while paging"
        }
        Write-Output "$pass $rate requests/s, $($valid.Count)/$Frames previews, $onTime within one nominal input interval, CPU $util%, system $system%, first photo $launch ms, reached $final"
        if($valid.Count) { Measure-XuanDistribution 'Input to observed paint (ms)' $valid.latency_ms | Format-Table -AutoSize }
        $drawn=@($rows|Where-Object {$null -ne $_.submit_latency_ms})
        if ($drawn.Count) {
            $within=@($drawn | Where-Object {$_.submit_latency_ms -lt 1000/$Hz}).Count
            Write-Output "D2D submissions $($drawn.Count)/$Frames, $within within one nominal input interval"
            Measure-XuanDistribution 'Input to D2D submission (ms)' $drawn.submit_latency_ms | Format-Table -AutoSize
        }
        $spacing=for($i=1;$i -lt $Frames;$i++) { [math]::Round($data[2*$i]-$data[2*$i-2],3) }
        Measure-XuanDistribution 'Time between requests (ms)' $spacing | Format-Table -AutoSize
        Get-XuanMemory $pass | Format-Table -AutoSize
        Start-Sleep -Milliseconds 500
    }
}
