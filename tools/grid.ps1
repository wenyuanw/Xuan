# Measure the Grid button to the first settled contact sheet. Launch a fresh
# process per sample. Reuse only the isolated profile's thumbnail directory.
param(
    [Parameter(Mandatory=$true)][string]$Album,
    [string]$Binary="dist\Xuan.exe",
    [ValidateRange(1,15)][int]$Runs=3
)
. (Join-Path $PSScriptRoot 'bench-common.ps1')

Invoke-XuanBenchmark $Album $Binary {
    $env:LOCALAPPDATA="$root\scratch"
    $profileDir=(New-Item -ItemType Directory -Path "$env:LOCALAPPDATA\Xuan\PhotoBrowser" -Force).FullName
    $cache=Join-Path $profileDir 'grid-v1'
    try {
        # Interleave off and on so both can benefit from OS file caching.
        $summary = foreach($pass in 0..(2*$Runs+1)) {
            $useCache=$pass % 2 -eq 1
            $name=if($pass -eq 0){'Warmup'}elseif($pass -eq 1){'Populate'}elseif($useCache){'Reopen'}else{'Disabled'}
            @{cache_grid=$useCache;theme='Light';grid_width=226} | ConvertTo-Json | Set-Content -LiteralPath "$profileDir\preferences.json" -Encoding ASCII
            $handle=$null
            $child=$desktop.StartViewer($exe,$source)
            $handle=[XuanNativeTests.Window]::new($child.Id,$desktop.DangerousGetHandle())
            $csv=Join-Path $root "xuan-presentation-$($child.Id).csv"
            $log=Join-Path $root "xuan-actions-$($child.Id).log"
            Show-XuanTestWindow
            Wait-XuanFrame '(?m)^0,(Fast|Fit|Full),'
            if($pass -eq 0){Write-Host $handle.Size()}
            Start-Sleep -Milliseconds 800
            # The explicit Grid button is idempotent, independent of the
            # current desktop's modifier state. Use the actual window width.
            if ($handle.Size() -notmatch '^(\d+) x'){throw 'Missing client size'}
            $width=[int]$Matches[1]/$handle.Scale
            $x=$width/2+$(if($width -ge 1090){78}else{42})
            $timer=[Diagnostics.Stopwatch]::StartNew()
            $handle.Click($x,29)
            do {
                $state=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
                if($state -match 'grid=true .*grid_hits=(\d+) grid_ready=true .*tiles=\d+,\d+,\d+,\d+'){
                    $ms=$timer.Elapsed.TotalMilliseconds
                    $hits=[int]$Matches[1]
                    break
                }
                if($child.HasExited -or $timer.Elapsed.TotalSeconds -gt 15) {throw 'Grid did not settle. Use Xuan 2.0 or later and at least two photos.'}
                [Threading.Thread]::Sleep(2)
            }while($true)
            if(!$useCache -and $hits){throw 'Disk thumbnails were used while disabled'}
            if($name -eq 'Reopen' -and !$hits){throw 'No cache hits when reopening the grid'}
            [PSCustomObject]@{Pass=$pass; Mode=$name; TimeMs=[math]::Round($ms,2); Hits=$hits}
            if ($useCache){Start-Sleep -Milliseconds 850}
            Stop-XuanBenchmark
        }
        $summary | Export-Csv -NoTypeInformation -LiteralPath "$root\grid.csv"
        $summary | Format-Table -AutoSize
        foreach($mode in @('Disabled','Reopen')){
            Measure-XuanDistribution $mode @($summary|Where-Object Mode -eq $mode|ForEach-Object TimeMs) | Format-Table -AutoSize
        }
    } finally {
        Stop-XuanBenchmark
        # Never clean the source or an existing app profile. Only generated
        # thumbnails in our fresh benchmark subdirectory are disposable.
        if(Test-Path -LiteralPath $cache){
            $item=Get-Item -LiteralPath $cache
            if($item.FullName -ne "$root\scratch\Xuan\PhotoBrowser\grid-v1" -or $item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Unexpected cache location'}
            foreach($file in Get-ChildItem -LiteralPath $item.FullName -File){
                if($file.Name -match '^[a-f0-9]{16}\.(xth|\d+\.part)$' -and !($file.Attributes -band [IO.FileAttributes]::ReparsePoint)){
                    Remove-Item -LiteralPath $file.FullName
                }
            }
        }
    }
}
