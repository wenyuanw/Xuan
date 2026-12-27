# End-to-end Win32 tests, isolated from the real photo and preference folders.
# Optional -CheckRecycle actually recycles one generated test fixture.
param([switch]$CheckRecycle,[string]$Executable='target\release\xuan.exe')
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'bench-common.ps1')
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$oldLocal = $env:LOCALAPPDATA
$oldTemp = $env:TEMP
$oldTmp = $env:TMP
$oldProfile = $env:XUAN_PROFILE
function Wait-XuanCondition([scriptblock]$Condition, [string]$Label) {
    $time = [Diagnostics.Stopwatch]::StartNew()
    while ($time.Elapsed.TotalSeconds -lt 8) {
        if (& $Condition) { Write-Output "OK $Label"; return }
        Start-Sleep -Milliseconds 35
    }
    throw "Check failed - $Label"
}
function Get-XuanAlbum {
    $file = Get-ChildItem -Path "$profileDir\Xuan\PhotoBrowser\albums\*.json" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($file) { Get-Content -LiteralPath $file.FullName -Raw -Encoding UTF8 | ConvertFrom-Json }
}
function Set-XuanFilter([int]$Index) {
    $window.Click(302,29)
    Wait-XuanCondition { (Get-Content -LiteralPath $log | Where-Object { $_ -like 'state *' } | Select-Object -Last 1) -match 'modal=Arrange ' } 'filter menu opened'
    $window.Click((202+75*$Index),133)
    $window.Click(414,344)
    Wait-XuanCondition { (Get-Content -LiteralPath $log | Where-Object { $_ -like 'state *' } | Select-Object -Last 1) -match 'modal=None ' } 'filter chosen'
}
function Start-XuanFixture([switch]$Resume) {
    $script:window=$null
    $folder=if($Resume){''}else{$pictures}
    $script:process=$desktop.StartViewer($binary,$folder)
    $script:window=[XuanNativeTests.Window]::new($process.Id,$desktop.DangerousGetHandle())
    if ($window.OnCurrentDesktop()) {throw 'Expected isolated desktop'}
    if (!$window.HasIcons()) {throw 'Missing large or small native window icon'}
    Write-Output 'OK window icons'
    $window.ShowBehind()
    $window.Resize(1200,760)
    $script:log = Join-Path $root "xuan-actions-$($process.Id).log"
    $script:csv = Join-Path $root "xuan-presentation-$($process.Id).csv"
    Wait-XuanCondition { (Test-Path -LiteralPath $csv) -and @(Import-Csv $csv).Count -gt 0 } 'window painted'
}
function Stop-XuanFixture {
    if ($process -and !$process.HasExited) {
        $window.Close()
        if (!$process.WaitForExit(5000)) {throw "Exit timed out"}
        if ($process.ExitCode -ne 0) {throw "Exit failed - $($process.ExitCode)"}
    }
}

try {
    $id = [Guid]::NewGuid().ToString('N')
    $root = (New-Item -Path "target\smoke-$id" -ItemType Directory).FullName
    $profileDir = (New-Item -Path "$root\state" -ItemType Directory).FullName
    $pictures = (New-Item -Path "$root\Xuan test & sample" -ItemType Directory).FullName
    $binary = Join-Path $root 'Xuan-profile.exe'
    Copy-Item -LiteralPath $Executable -Destination $binary
    $icon = Get-ChildItem -Path 'target\release\build\xuan\*\out\icon.png' | Select-Object -First 1
    if (!$icon) { $icon = Get-ChildItem -Path 'target\release\build\xuan-*\out\icon.png' | Select-Object -First 1 }
    if (!$icon) {throw 'Build the release executable first'}
    # Pairing is exercised using harmless copies of the executable icon.
    # Actual sensor previews are verified separately by examples/probe.rs.
    $stem = "A-Xuan-smoke-$id"
    $raw = Join-Path $pictures "$stem.ARW"
    $jpg = Join-Path $pictures "$stem.JPG"
    foreach ($file in @($raw,$jpg,"$pictures\B.png","$pictures\C.png")) {
        Copy-Item -LiteralPath $icon.FullName -Destination $file
    }
    $env:LOCALAPPDATA=$profileDir
    $env:TEMP=$root
    $env:TMP=$root
    $env:XUAN_PROFILE='1'
    $desktop=[XuanNativeTests.BenchDesktop]::new()
    Start-XuanFixture
    $window.Key(80) # Pick first pair
    $window.Key(39)
    $window.Key(88) # Reject second exposure
    Wait-XuanCondition {
        $album=Get-XuanAlbum
        $album.last_file -eq 'B.png' -and ($album.decisions.PSObject.Properties.Value -contains 'Pick') -and ($album.decisions.PSObject.Properties.Value -contains 'Reject')
    } 'saved two decisions'
    Set-XuanFilter 1
    Wait-XuanCondition { (Get-XuanAlbum).last_file -eq "$stem.ARW" } 'filtered to selected pair'
    Set-XuanFilter 2
    Wait-XuanCondition { (Get-XuanAlbum).last_file -eq 'B.png' } 'filtered to rejected photo'
    Set-XuanFilter 0
    Start-Sleep -Milliseconds 140
    $window.Key(71) # Grid
    Start-Sleep -Milliseconds 220
    $window.Key(39)
    $window.Key(13) # Open selected tile
    Wait-XuanCondition { (Get-XuanAlbum).last_file -eq 'C.png' } 'grid navigation'
    Stop-XuanFixture
    Start-XuanFixture -Resume
    Wait-XuanCondition { (Import-Csv $csv | Select-Object -First 1).id -eq '2' } 'restored last active photo'
    $window.Key(36)
    Wait-XuanCondition { (Get-XuanAlbum).last_file -eq "$stem.ARW" } 'first exposure'
    $window.Key(46)
    Start-Sleep -Milliseconds 220
    $window.Key(27)
    Start-Sleep -Milliseconds 220
    if (!(Test-Path -LiteralPath $raw) -or !(Test-Path -LiteralPath $jpg)) {throw 'Cancel did not retain files'}
    Write-Output 'OK cancel preserved both files'
    if ($CheckRecycle) {
        $album = Get-XuanAlbum
        if ($album.dir -ne $pictures -or $album.last_file -ne "$stem.ARW" -or (Get-FileHash -LiteralPath $jpg).Hash -ne (Get-FileHash -LiteralPath $icon.FullName).Hash) {
            throw 'Fixture validation failed'
        }
        $window.Key(46)
        Start-Sleep -Milliseconds 180
        $window.Click(735,369)
        Wait-XuanCondition { (Get-Content -LiteralPath $log -Raw) -match 'up .*Choose\(Jpeg\) Choose\(Jpeg\)' } 'JPG only option'
        $window.Click(740,505)
        Wait-XuanCondition { !(Test-Path -LiteralPath $jpg) -and (Test-Path -LiteralPath $raw) } 'only fixture JPEG recycled'
        Wait-XuanCondition {
            $after = Get-XuanAlbum
            $keys=@($after.decisions.PSObject.Properties.Name)
            $keys.Count -eq 2 -and ($after.decisions.PSObject.Properties.Value -contains 'Pick') -and ($after.decisions.PSObject.Properties.Value -contains 'Reject')
        } 'remaining RAW kept its pick and other reject unchanged'
        $shell = New-Object -ComObject Shell.Application
        $recycled = $shell.NameSpace(10).Items() | Where-Object {$_.Name -eq "$stem.JPG" -or $_.Name -eq $stem}
        if (!$recycled) {throw 'Fixture was not present in Recycle Bin'}
        Write-Output 'OK verified fixture in Recycle Bin'
    }
    Stop-XuanFixture
    Write-Output "Passed. Isolated fixtures and logs in $root"
} finally {
    Stop-XuanFixture
    if ($desktop) { $desktop.Dispose() }
    $env:LOCALAPPDATA=$oldLocal
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    $env:XUAN_PROFILE=$oldProfile
    Pop-Location
}
