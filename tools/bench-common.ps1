# Shared, isolated measurement environment for release executables.
. (Join-Path $PSScriptRoot 'window-test.ps1')
if (-not ('XuanNativeTests.BenchDesktop' -as [type])) {
    Add-Type -Path (Join-Path $PSScriptRoot 'bench-desktop.cs')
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
