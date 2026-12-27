# Fixed-rate, read-only paging benchmark. Runs in an isolated profile.
# The measured end is observation of a submitted frame, not physical scanout.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(1,120)][int]$Hz=30,
    [ValidateRange(2,50000)][int]$Frames=600,
    [ValidateRange(0,10000)][int]$SettleMs=1100,
    [switch]$Reverse,
    # Repeat 12 forward / 4 back continuously, with no pause at turns.
    [switch]$Backtrack,
    [switch]$DiskTest,
    [switch]$NoAhead,
    [ValidateRange(-1,5000)][int]$InterruptRawMs=-1
)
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
        $child=Start-Process -FilePath $exe -ArgumentList ('"'+$source+'"') -WindowStyle Hidden -PassThru
    } finally {
        $env:XUAN_DISK_BENCH=$disk
        $env:XUAN_NO_AHEAD=$disable
    }
    $handle=[XuanNativeTests.Window]::new($child.Id)
    $csv=Join-Path $root "$tag-presentation-$($child.Id).csv"
    $log=Join-Path $root "$tag-actions-$($child.Id).log"
    $handle.ShowBehind()
    Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
    $launch=$timer.ElapsedMilliseconds
    Start-Sleep -Milliseconds $SettleMs
    if ((Read-XuanLog $log) -notmatch 'folders=1 count=(\d+) grid=false' -or [int]$Matches[1] -le $highest) {
        throw 'Use a larger album or reduce Frames'
    }
    if($DiskTest -and (Read-XuanLog $log) -notmatch 'unbuffered=\d+ fallback=\d+ forced=true') {throw 'DiskTest requires --features disk-bench with forced reads enabled'}
    Write-Output $handle.Size()
    if($Backtrack){Write-Output 'Backtrack 12/4. Only previews observed before the next key count.'}
    $passes=@('Forward')
    if($Reverse) {$passes+='Reverse'}
    foreach($pass in $passes){
        if($pass -eq 'Reverse'){[array]::Reverse($route)}
        if($InterruptRawMs -ge 0){
            $handle.Key(82)
            if($InterruptRawMs -gt 0){Start-Sleep -Milliseconds $InterruptRawMs}
        }
        $child.Refresh()
        $cpu=$child.TotalProcessorTime.TotalMilliseconds
        $data=$handle.Stream($csv,$route,$Hz,[bool]$Backtrack)
        $child.Refresh()
        $duration=$data[2*$Frames-2]-$data[0]
        $rate=[math]::Round(($Frames-1)*1000/$duration,2)
        $util=[math]::Round(100*($child.TotalProcessorTime.TotalMilliseconds-$cpu)/($duration+250+1000/$Hz)/[Environment]::ProcessorCount,1)
        $rows=for($i=0;$i -lt $Frames;$i++){
            $delay=if($data[2*$i+1] -ge 0){ [math]::Round($data[2*$i+1]-$data[2*$i],3) }
            $id=$route[$i+1]
            [PSCustomObject]@{id=$id; request_ms=[math]::Round($data[2*$i],3); observed_ms=[math]::Round($data[2*$i+1],3); latency_ms=$delay}
        }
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
        Write-Output "$pass $rate requests/s, $($valid.Count)/$Frames previews, $onTime within one nominal input interval, CPU $util%, first photo $launch ms, reached $final"
        Measure-XuanDistribution 'Input to observed paint (ms)' $valid.latency_ms | Format-Table -AutoSize
        Get-XuanMemory $pass | Format-Table -AutoSize
        $rows | Export-Csv -NoTypeInformation -LiteralPath "$root\stream-$pass.csv"
        Start-Sleep -Milliseconds 500
    }
}
