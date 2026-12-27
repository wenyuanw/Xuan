# Shared, isolated measurement environment for release executables.
. (Join-Path $PSScriptRoot 'window-test.ps1')
if (-not ('XuanNativeTests.BenchDesktop' -as [type])) {
    Add-Type -Path (Join-Path $PSScriptRoot 'bench-desktop.cs')
}

# Exercise the same B/Enter path as a user. Wait until the analysis actually
# reads previews. Record progress so a disabled worker cannot pass as idle.
function Get-XuanSweepPosition {
    $last=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
    if($last -match 'inspecting=true paused=false .*swept=(\d+)'){return [int]$Matches[1]}
    return -1
}
# Use only state samples during navigation, excluding the 500 ms idle gap
# between directions and the delay spent opening/closing the analysis panel.
function Get-XuanSweepRange([int]$Offset) {
    $rows=(Read-XuanLog $log).Substring($Offset)
    $samples=[regex]::Matches($rows,'(?m)^state .*inspecting=true paused=false .*swept=(\d+)')
    if($samples.Count -lt 2){throw 'Missing analysis samples during navigation'}
    $start=[int]$samples[0].Groups[1].Value
    $end=[int]$samples[-1].Groups[1].Value
    if($end -lt $start -or $rows -match '(?m)^state .*inspecting=false'){throw 'Lost analysis worker during navigation'}
    "Background progress during navigation $start -> $end ($($samples.Count) samples)"
}
function Start-XuanSweep {
    $handle.Key(66)
    $handle.Key(13)
    $ready=[Diagnostics.Stopwatch]::StartNew()
    do{
        Start-Sleep -Milliseconds 25
        if($child.HasExited){throw 'Viewer exited before background analysis'}
        $done=Get-XuanSweepPosition
    }while($done -lt 2 -and $ready.Elapsed.TotalSeconds -lt 12)
    if($done -lt 2){throw 'Analysis did not start. Use Xuan 2.0 or newer and a large album.'}
    $handle.Key(27)
    Write-Host "Analysis started ($done previews processed)"
}

function Measure-XuanDistribution([string]$Metric,[double[]]$Values) {
    if (!$Values.Count) {throw "No samples: $Metric"}
    $sorted=@($Values|Sort-Object)
    $n=$sorted.Count
    [PSCustomObject]@{
        Metric=$Metric; N=$n
        Median=[math]::Round(($sorted[[math]::Floor(($n-1)/2)]+$sorted[[math]::Floor($n/2)])/2,2)
        P95=$sorted[[math]::Ceiling(0.95*$n)-1]
        P99=$sorted[[math]::Ceiling(0.99*$n)-1]
        Max=$sorted[-1]
    }
}
function Read-XuanLog([string]$File) {
    $stream=[IO.File]::Open($File,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite)
    try {
        $reader=[IO.StreamReader]::new($stream)
        try {return $reader.ReadToEnd()} finally {$reader.Dispose()}
    } finally {$stream.Dispose()}
}
function Wait-XuanFrame([string]$Pattern) {
    $timeout=[Diagnostics.Stopwatch]::StartNew()
    while ($timeout.Elapsed.TotalSeconds -lt 10) {
        if ($child.HasExited) {throw 'Benchmark window closed'}
        if ([IO.File]::Exists($csv) -and (Read-XuanLog $csv) -match $Pattern) {return}
        [Threading.Thread]::Sleep(1)
    }
    throw "Timed out looking for $Pattern"
}
function Get-XuanMemory([string]$Mode) {
    $child.Refresh()
    [PSCustomObject]@{Stage=$Mode; WorkingMiB=[math]::Round($child.WorkingSet64/1MB,1)
        PrivateMiB=[math]::Round($child.PrivateMemorySize64/1MB,1)
        PeakWorkingMiB=[math]::Round($child.PeakWorkingSet64/1MB,1)}
}
function Show-XuanTestWindow {
    if ($handle.OnCurrentDesktop()) {throw 'Benchmark window on interactive desktop'}
    $handle.ShowBehind()
}
function Stop-XuanBenchmark {
    if ($child -and !$child.HasExited -and $child.Path -eq $exe) {
        # This is the exact per-run EXE copy inside our disposable profile.
        try {
            if (!$handle) {throw 'No test window to close'}
            $handle.Close()
            if (!$child.WaitForExit(7000)) {throw 'Benchmark close timed out'}
            if ($child.ExitCode -ne 0) {throw "Exit $($child.ExitCode)"}
        } finally {
            if (!$child.HasExited) {$child.Kill(); [void]$child.WaitForExit(3000)}
        }
    }
}
function Invoke-XuanBenchmark([string]$Album,[string]$Binary,[scriptblock]$RunTest) {
    $ErrorActionPreference='Stop'
    $source=(Get-Item -LiteralPath $Album).FullName
    if (!(Test-Path -LiteralPath $source -PathType Container)) {throw 'Choose a directory'}
    Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
    $originalLocal=$env:LOCALAPPDATA
    $originalTemp=$env:TEMP
    $originalTmp=$env:TMP
    $originalProfile=$env:XUAN_PROFILE
    $oldProfile=$env:LUMA_PROFILE
    $child=$null
    $handle=$null
    $desktop=$null

    try {
        $id=[guid]::NewGuid().ToString('N')
        $root=(New-Item -ItemType Directory -Path "target\bench-$id").FullName
        $exe=Join-Path $root 'Xuan-profile.exe'
        Copy-Item -LiteralPath $Binary -Destination $exe
        if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $Binary).Hash) {throw 'Executable mismatch'}
        # A self-built EXE can run without LibRaw. Reproduce the shipped
        # camera fallback when the pinned decoder accompanies this binary.
        $vendor=Join-Path (Split-Path -Parent (Get-Item -LiteralPath $Binary).FullName) 'Xuan.LibRaw.dll'
        if(Test-Path -LiteralPath $vendor -PathType Leaf){
            if((Get-FileHash -LiteralPath $vendor).Hash -ne '2C4DF36D9011267FD3FFD5C23E80D69D5F42C3D503F03AC02448F5C8A7FE0FA2'){throw 'Unexpected camera library'}
            Copy-Item -LiteralPath $vendor -Destination (Join-Path $root 'Xuan.LibRaw.dll')
        }
        Write-Output "Output: $root"
        $env:TEMP=$root
        $env:TMP=$root
        $env:XUAN_PROFILE='1'
        $env:LUMA_PROFILE='1'
        $tag=if((Get-Item -LiteralPath $exe).VersionInfo.ProductName -like '*Luma*'){'luma'}else{'xuan'}
        # If Windows disallows a separate desktop, fail before opening an album.
        $desktop=[XuanNativeTests.BenchDesktop]::new()
        . $RunTest
    } finally {
        try {Stop-XuanBenchmark} finally {
            if ($desktop) {$desktop.Dispose()}
            $env:LOCALAPPDATA=$originalLocal
            $env:TEMP=$originalTemp
            $env:TMP=$originalTmp
            $env:XUAN_PROFILE=$originalProfile
            $env:LUMA_PROFILE=$oldProfile
            Pop-Location
        }
    }
}
