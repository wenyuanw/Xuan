# R-to-RAW timing across the first photos of a Sony ARW album. Read-only.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(1,100)][int]$Samples=10,
    [switch]$CheckRetry
)
. (Join-Path $PSScriptRoot 'bench-common.ps1')
Invoke-XuanBenchmark $Album $Binary {
    $env:LOCALAPPDATA=$root
    $child=Start-Process -FilePath $exe -ArgumentList ('"'+$source+'"') -WindowStyle Hidden -PassThru
    $handle=[XuanNativeTests.Window]::new($child.Id)
    $csv=Join-Path $root "$tag-presentation-$($child.Id).csv"
    $log=Join-Path $root "$tag-actions-$($child.Id).log"
    $handle.ShowBehind()
    Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
    Start-Sleep -Milliseconds 1100
    if ((Read-XuanLog $log) -notmatch 'folders=1 count=(\d+) grid=false' -or [int]$Matches[1] -lt $Samples) {
        throw 'Use a larger ARW album or reduce Samples'
    }
    Write-Output $handle.Size()
    $rows=for($i=0;$i -lt $Samples;$i++){
        if($i -gt 0){
            $handle.Key(39)
            Wait-XuanFrame "(?m)^$i,(Fast|Fit|Full),"
            Start-Sleep -Milliseconds 400
        }
        if ($CheckRetry) {
            # Interrupt the first attempt and immediately request the same
            # exposure again. The cancelled job may still be in a disk read.
            $handle.Key(82)
            [Threading.Thread]::Sleep(@(15,45,90)[$i % 3])
            $handle.Key(82)
            if ((Read-XuanLog $csv) -match "(?m)^$i,(Sensor|SystemRaw),") {
                throw 'First decode completed before cancellation, retry not exercised'
            }
        }
        $handle.Key(82)
        Wait-XuanFrame "(?m)^$i,(Sensor|SystemRaw),"
        $frame=(Read-XuanLog $csv) -split '\r?\n' | ConvertFrom-Csv | Where-Object {[int]$_.id -eq $i -and $_.level -in @('Sensor','SystemRaw')} | Select-Object -Last 1
        $memory=Get-XuanMemory 'Sensor'
        $codec=if($frame.source){$frame.source}else{'Windows'}
        if ($CheckRetry -and $codec -ne 'Sensor') { throw 'Retry did not return a native sensor frame' }
        [PSCustomObject]@{id=$i; decoder=$codec; elapsed_ms=[double]$frame.elapsed_ms; paint_ms=[double]$frame.paint_ms; peak_MiB=$memory.PeakWorkingMiB}
        $handle.Key(82)
        Start-Sleep -Milliseconds 100
    }
    $rows | Export-Csv -NoTypeInformation -LiteralPath "$root\sensors.csv"
    $rows | Format-Table -AutoSize
    $metric=if($CheckRetry){'Retry R to RAW (ms)'}else{'R to RAW (ms)'}
    Measure-XuanDistribution $metric $rows.elapsed_ms | Format-Table -AutoSize
    Get-XuanMemory 'End' | Format-Table -AutoSize
}
