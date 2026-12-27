# Isolated tests for native window input. No user directory is accepted.
param([switch]$CheckRecycle,[switch]$LegacyProfile,[string]$Executable='target\release\xuan.exe')
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'bench-common.ps1')
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
$oldLocal=$env:LOCALAPPDATA
$oldTemp=$env:TEMP
$oldTmp=$env:TMP
$oldProfile=$env:XUAN_PROFILE
function Wait-XuanState([string]$Pattern, [string]$Label) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $s=''
    while ($timer.Elapsed.TotalSeconds -lt 8) {
        if ($process.HasExited) {throw "Test process exited while checking $Label"}
        if (Test-Path -LiteralPath $log) {
            $s=Get-Content -LiteralPath $log -Encoding UTF8 | Where-Object { $_ -like 'state *' } | Select-Object -Last 1
            if ($s -match $Pattern -and $s -match 'loading=false busy=false') {
                Write-Output "OK $Label"
                return
            }
        }
        Start-Sleep -Milliseconds 30
    }
    Get-Content -LiteralPath $log -Tail 8
    throw "Check failed for $Label ($s)"
}
function Start-XuanInteraction([switch]$Resume) {
    $script:window=$null
    $folder=if($Resume){''}else{$first}
    $script:process=$desktop.StartViewer($binary,$folder)
    $script:window=[XuanNativeTests.Window]::new($process.Id,$desktop.DangerousGetHandle())
    if ($window.OnCurrentDesktop()) {throw 'Expected isolated desktop'}
    $process.Refresh()
    if ($process.Path -ne $binary) {throw 'Wrong executable'}
    $script:log=Join-Path $root "xuan-actions-$($process.Id).log"
    $window.ShowBehind()
    $window.Resize(1200,760)
}
function Stop-XuanInteraction {
    if ($process -and $window -and !$process.HasExited -and $process.Path -eq $binary) {
        $window.Close()
        if (!$process.WaitForExit(5000) -or $process.ExitCode -ne 0) {throw 'Test window did not close cleanly'}
    }
}
try {
    $id=[Guid]::NewGuid().ToString("N")
    $root=(New-Item -Path "target\interaction-$id" -ItemType Directory).FullName
    Write-Output "Fixtures: $root"
    $binary=Join-Path $root 'Xuan-profile.exe'
    Copy-Item -LiteralPath $Executable -Destination $binary
    $first=(New-Item -ItemType Directory -Path "$root\A\Roll & Test" -Force).FullName
    $second=(New-Item -ItemType Directory -Path "$root\B\Roll & Test" -Force).FullName
    $profileDir=(New-Item -ItemType Directory -Path "$root\State").FullName
    $dataRoot=Join-Path $profileDir 'Xuan\PhotoBrowser'
    if($LegacyProfile) {
        $dataRoot=(New-Item -ItemType Directory -Path "$profileDir\Luma\PhotoBrowser" -Force).FullName
    }
    $env:LOCALAPPDATA=$profileDir
    $env:TEMP=$root
    $env:TMP=$root
    $env:XUAN_PROFILE='1'
    $desktop=[XuanNativeTests.BenchDesktop]::new()
    $icon=Get-ChildItem -Path 'target\release\build\xuan\*\out\icon.png','target\release\build\xuan-*\out\icon.png' -ErrorAction SilentlyContinue | Select-Object -First 1
    if (!$icon) {throw 'Run the release build first'}
    $stem="A-Xuan-interaction-$id"
    foreach ($dir in @($first,$second)) {
        foreach ($name in @("$stem.ARW","$stem.JPG",'B.png','C.png','D.png','E.png')) {
            Copy-Item -LiteralPath $icon.FullName -Destination (Join-Path $dir $name)
        }
    }
    Start-XuanInteraction
    Wait-XuanState 'folders=1 count=5 .*stars=0 rejects=0' 'empty local state'
    $window.DropDirectories([string[]]@($first,$second,$first))
    Wait-XuanState 'folders=2 count=10 ' 'two dropped folders, deduplicated'
    $window.Key(36)
    $window.Resize(880,760)
    $window.Wheel(500,710,-120)
    Wait-XuanState 'pos=0 .*strip_x=[1-9]\d* scrolling=false' 'filmstrip wheel settles without paging'
    $window.Wheel(500,710,120)
    Wait-XuanState 'pos=0 .*strip_x=0 scrolling=false' 'filmstrip reverses back to the start'
    $window.Resize(1200,760)
    Start-Sleep -Milliseconds 150
    $window.Click(72,643)
    Wait-XuanState 'pos=0 .*modal=Sources' 'filename opens source chooser'
    $window.Click(125,516)
    Wait-XuanState 'modal=None .*jpg=true' 'choose paired JPEG'
    $window.Click(72,643)
    Wait-XuanState 'modal=Sources' 'reopen sources'
    $window.Click(125,480)
    Wait-XuanState 'modal=None .*jpg=false raw=None' 'restore camera preview'
    $window.Click(344,643)
    Wait-XuanState 'modal=PhotoMenu' 'single photo actions'
    $window.Click(308,504)
    Wait-XuanState 'modal=Export .*Current' 'copy targets only the current photo'
    $window.Key(27)
    $window.Click(1140,643)
    Wait-XuanState 'grid=false .*full=true' 'photo toolbar enters immersive view'
    $window.Key(27)
    Wait-XuanState 'pos=0 .*full=false' 'exit restores current photo'
    $window.Click(915,643)
    Wait-XuanState 'modal=PaceMenu' 'open speed selector'
    $window.Click(905,442)
    Wait-XuanState 'modal=None .*speed=3' 'directly choose three photos per second'
    $window.Click(844,643)
    Wait-XuanState 'pos=[1-9] .*scan=true speed=3' 'play from the photo toolbar'
    $window.Click(915,643)
    Wait-XuanState 'modal=PaceMenu scan=true speed=3' 'speed selection does not pause playback'
    $window.Click(905,478)
    Wait-XuanState 'modal=None scan=true speed=6' 'change the running timer to six photos per second'
    $window.Key(27)
    $window.Key(36)
    $window.Key(83)
    Wait-XuanState 'pos=[1-9] .*scan=true speed=6' 'native auto paging'
    $window.Click(645,583)
    Wait-XuanState 'speed=12' 'change speed in place'
    $window.Key(27)
    Wait-XuanState 'scan=false speed=12' 'pause without leaving the viewer'
    $window.Key(36)
    $window.Key(83)
    $null=$window.Send(8,0,0)
    Wait-XuanState 'scan=false' 'focus loss stops the slideshow'
    $window.Key(36)
    Wait-XuanState 'pos=0 .*scan=false' 'restart at the beginning'
    $window.Hold(1159,338,470)
    Wait-XuanState 'pos=[2-8] .*scan=false' 'hold the right arrow for repeated advances'
    Start-Sleep -Milliseconds 110
    $stopped=[regex]::Matches((Get-Content -LiteralPath $log -Raw -Encoding UTF8),'pos=\d+ ')[-1].Value
    Start-Sleep -Milliseconds 250
    Wait-XuanState $stopped 'release stops the arrow timer'
    $window.Click(41,338)
    $previous=[int]($stopped -replace '\D','')-1
    Wait-XuanState "pos=$previous " 'a short arrow click moves exactly once'
    $window.Key(36)
    $window.Drag(64,701,486,701,0)
    Wait-XuanState 'pos=4 .*scan=false' 'scrub the fixed filmstrip without recentering'
    $window.Key(36)
    $cacheDir=New-Item -ItemType Directory -Force -Path "$dataRoot\grid-v1"
    $sample=Join-Path $cacheDir.FullName '12345678abcdefff.xth'
    $marker=Join-Path $cacheDir.FullName 'keep.txt'
    [IO.File]::WriteAllBytes($sample,[byte[]]::new(256))
    [IO.File]::WriteAllText($marker,'keep')
    $window.Click(1022,29)
    Wait-XuanState 'modal=Settings .*advance=false cache=true usage=Some\(256\)' 'real local usage excludes unrelated files'
    $window.Click(995,142)
    Wait-XuanState 'modal=Settings .*advance=true cache=true' 'auto-advance stays inside settings'
    $window.Click(995,142)
    $window.Click(995,218)
    Wait-XuanState 'modal=Settings .*advance=false cache=false' 'cache can be paused independently'
    $window.Click(995,218)
    $window.Click(984,308)
    Wait-XuanState 'modal=ClearCache .*cache=true' 'cache cleanup requires confirmation'
    $window.Key(27)
    Wait-XuanState 'modal=None' 'escape cancels cleanup'
    if (!(Test-Path -LiteralPath $sample)) {throw 'Cleanup ran before confirmation'}
    $window.Click(1022,29)
    Wait-XuanState 'modal=Settings .*usage=Some\(256\)' 'cancel preserved existing cache'
    $window.Click(984,308)
    Wait-XuanState 'modal=ClearCache' 'reopen cleanup'
    $window.Key(13)
    Wait-XuanState 'modal=None .*usage=None' 'confirmed cache cleanup completed'
    if ((Test-Path -LiteralPath $sample) -or !(Test-Path -LiteralPath $marker)) {throw 'Incorrect cache cleanup scope'}
    $window.Click(1022,29)
    Wait-XuanState 'modal=Settings .*usage=Some\(0\)' 'cleared cache reports zero'
    $window.Click(984,29)
    Wait-XuanState 'modal=Appearance' 'native theme popover'
    $window.Click(984,151)
    Wait-XuanState 'theme=Dark light=false .*modal=None' 'dark mode'
    $window.Key(76)
    Wait-XuanState 'theme=Light light=true ' 'L switches to light'
    $window.Click(984,29)
    Wait-XuanState 'modal=Appearance' 'keyboard theme navigation'
    $window.Key(40)
    $window.Key(39)
    $window.Key(13)
    Wait-XuanState 'pos=0 theme=Dark light=false .*modal=None' 'arrow keys stay in the theme menu'
    $window.Click(984,29)
    Wait-XuanState 'modal=Appearance' 'reopen themes for tab navigation'
    $window.Key(9)
    $window.Key(32)
    Wait-XuanState 'stars=0 .*pos=0 theme=Light .*modal=None' 'Tab and Space choose a theme without marking a photo'
    $window.Click(165,29)
    Wait-XuanState 'modal=Folders' 'folder list'
    $window.Click(275,210)
    Wait-XuanState 'folders=2 count=5 .*item=Some\(5\)' 'folder menu limits the viewer to one directory'
    $window.Click(165,29)
    Wait-XuanState 'modal=Folders' 'switch back to all folders'
    $window.Click(237,117)
    Wait-XuanState 'folders=2 count=10 .*pos=5 .*modal=None' 'all folders preserves position'
    $window.Key(36)
    $window.Click(165,29)
    Wait-XuanState 'modal=Folders' 'folder shortcuts'
    $window.Click(403,210)
    Wait-XuanState 'pos=5 .*modal=None' 'jump to second roll'
    $window.Click(165,29)
    Wait-XuanState 'modal=Folders' 'folder list reopened'
    $window.Click(443,210)
    Wait-XuanState 'folders=1 count=5 ' 'remove from view'
    if (!(Test-Path -LiteralPath "$second\$stem.ARW")) {throw 'Folder removal affected a fixture'}
    $window.DropDirectories([string[]]@($first,$second))
    Wait-XuanState 'folders=2 count=10 ' 'reopen both folders'
    $window.Key(36)
    $window.Click(600,29)
    Wait-XuanState 'pos=0 .*compare=true pin=Some\(1\)' 'compare current with adjacent'
    $window.Click(1140,643)
    Wait-XuanState 'compare=true pin=Some\(1\) .*full=true' 'fullscreen retains the pair'
    $window.Key(27)
    Wait-XuanState 'pos=0 .*compare=true pin=Some\(1\) .*full=false' 'return from fullscreen retains the pair'
    $window.Click(344,643)
    Wait-XuanState 'modal=PhotoMenu' 'right candidate actions'
    $window.Click(319,542)
    Wait-XuanState 'modal=Sidecars .*scope=Current examined=1' 'sidecar check excludes the left reference'
    $window.Key(27)
    $window.Key(39)
    Wait-XuanState 'pos=2 .*compare=true pin=Some\(1\)' 'skip the pinned image'
    $window.Key(87)
    Wait-XuanState 'pos=1 .*compare=true pin=Some\(2\)' 'swap keeps two different images'
    $window.Key(86)
    Wait-XuanState 'pos=2 .*compare=true pin=Some\(1\)' 'set candidate as the new reference'
    $window.Drag(600,340,692,340,0)
    Wait-XuanState 'link=true split=58 ' 'drag divider'
    $window.Key(116)
    Start-Sleep -Milliseconds 180
    Wait-XuanState 'pos=2 .*compare=true pin=Some\(1\) link=true split=58' 'refresh keeps exact pin, candidate and divider'
    $window.Inspect(328,330,$true)
    Wait-XuanState 'link=true .*zoom=(?!1\.00).*left=(?!1\.00)' 'right-click inspection synchronizes both images'
    $window.Inspect(328,330,$false)
    Wait-XuanState 'link=true .*zoom=1.00 left=1.00' 'release restores fit'
    $window.Key(89)
    Wait-XuanState 'link=false' 'independent zoom'
    $window.Inspect(328,330,$true)
    Wait-XuanState 'link=false .*zoom=1.00 left=(?!1\.00)' 'independent inspection leaves candidate alone'
    $window.Inspect(328,330,$false)
    $window.Key(89)
    $window.Key(67)
    Wait-XuanState 'pos=2 .*compare=false pin=None' 'exit keeps right-hand photo'
    $window.Key(71)
    Wait-XuanState 'grid=true selected=0 ' 'grid'
    $window.Key(70)
    Wait-XuanState 'grid=true .*full=false' 'no app fullscreen from grid'
    # Drag into the ends of the track, then restore the original width.
    $window.Drag(1088,80,1020,80,0)
    Wait-XuanState 'grid=true selected=0 .*width=136 ' 'grid slider lower bound'
    $window.Drag(1052,80,1176,80,0)
    Wait-XuanState 'grid=true selected=0 .*width=380 ' 'grid slider upper bound'
    $window.Wheel(548,335,-120)
    Wait-XuanState 'grid=true selected=0 .*grid_y=[1-9]\d* .*scrolling=false' 'grid scroll settles without selection'
    $window.Wheel(548,335,-120)
    $window.Wheel(548,335,600)
    Wait-XuanState 'grid=true selected=0 .*grid_y=0 .*scrolling=false' 'reverse wheel retargets the grid'
    $window.Click(1101,80)
    Wait-XuanState 'grid=true selected=0 .*width=258 ' 'grid slider midpoint'
    $window.Click(1032,80)
    Wait-XuanState 'grid=true selected=0 .*width=226 ' 'grid size button restores width'
    # Switch scope before selection. The two test folders share a name but not a path.
    $window.Click(94,204)
    Wait-XuanState 'folders=2 count=5 grid=true selected=0' 'restrict to one source'
    $window.Key(88)
    Wait-XuanState 'count=5 grid=true .*rejects=1' 'local reject'
    $window.Click(94,166)
    Wait-XuanState 'count=5 grid=true .*rejects=0' 'out-of-scope reject is not a batch target'
    $window.Click(94,204)
    Wait-XuanState 'count=5 grid=true .*rejects=1' 'restore scoped mark count'
    $window.Key(85)
    $window.Click(80,124)
    Wait-XuanState 'folders=2 count=10 grid=true selected=0 .*rejects=0' 'all folders'
    # Allow the asynchronous square samples to settle into five columns.
    Start-Sleep -Milliseconds 290
    $window.Click(323,190)
    Wait-XuanState 'grid=true selected=1 .*pos=0 ' 'single selection'
    $window.Click(706,190,8)
    Wait-XuanState 'selected=2 .*pos=2 ' 'Ctrl-click'
    $window.Click(789,716)
    Wait-XuanState 'grid=false selected=0 .*pos=2 .*compare=true pin=Some\(0\)' 'compare two selected grid photos'
    $window.Key(46)
    Wait-XuanState 'modal=Delete .*Current.*compare=true pin=Some\(0\)' 'delete targets the candidate alone'
    $window.Key(27)
    $window.Key(71)
    Wait-XuanState 'grid=true selected=0 .*compare=false' 'exit compare into grid'
    $window.Click(323,190)
    $window.Click(706,190,8)
    $window.Click(1060,190,4)
    Wait-XuanState 'selected=3 .*pos=4 ' 'Shift-click range'
    $window.Drag(219,114,515,249,0)
    Wait-XuanState 'selected=2 .*pos=1 ' 'drag rectangle'
    $window.Click(653,716)
    Wait-XuanState 'selected=2 stars=2 rejects=0 ' 'two picks'
    $window.Click(906,29)
    Wait-XuanState 'selected=2 .*modal=Organize' 'top level organize menu with two selected'
    $window.Click(854,160)
    Wait-XuanState 'selected=2 .*modal=Sidecars .*scope=List examined=10' 'organize addresses the visible list instead of the smaller selection'
    $window.Key(27)
    Wait-XuanState 'selected=2 .*modal=None' 'selection survives list inspection'
    $window.Click(962,716)
    Wait-XuanState 'selected=2 .*modal=PhotoMenu' 'selection-specific actions'
    $window.Click(816,568)
    Wait-XuanState 'selected=2 .*modal=Sidecars .*scope=Selection examined=2' 'inspect only the two selected sidecars'
    $window.Key(27)
    Wait-XuanState 'selected=2 .*modal=None' 'cancel selected sidecar dialog'
    $window.Click(581,716)
    Wait-XuanState 'selected=2 stars=2 .*rating=4 ' 'four stars from floating toolbar'
    $window.Click(962,716)
    Wait-XuanState 'modal=PhotoMenu' 'clear selection rating separately'
    $window.Click(821,655)
    Wait-XuanState 'selected=2 stars=2 .*modal=None .*rating=0 ' 'clear ratings preserves picks'
    $window.Click(380,149)
    Wait-XuanState 'selected=2 stars=1 rejects=0 ' 'corner flag only edits that card and keeps the batch'
    $window.Click(380,149)
    Wait-XuanState 'selected=2 stars=2 rejects=0 ' 'restore corner flag without losing selection'
    $window.Inspect(350,188,$true)
    $window.Inspect(350,188,$false)
    Wait-XuanState 'selected=2 .*modal=Context' 'right-click keeps selection'
    $window.Click(440,348)
    Wait-XuanState 'selected=2 stars=0 rejects=2 .*modal=None' 'mark selection via context menu'
    $window.Click(962,716)
    Wait-XuanState 'modal=PhotoMenu' 'selection overflow actions'
    $window.Click(821,620)
    Wait-XuanState 'selected=2 stars=0 rejects=0 ' 'clear marks'
    $window.Click(910,716)
    Wait-XuanState 'selected=2 .*modal=Delete .*Selection' 'toolbar delete targets current selection'
    $window.Key(27)
    Wait-XuanState 'selected=2 .*modal=None' 'cancel retains selection'
    $window.Key(27)
    Wait-XuanState 'grid=true selected=0 ' 'Esc clears selection first'
    $window.Click(876,80)
    Wait-XuanState 'selected=10 ' 'select all'
    $window.Click(256,149)
    Wait-XuanState 'selected=9 ' 'toggle checkbox'
    $window.Click(323,190)
    $window.Click(323,380,8)
    Wait-XuanState 'selected=2 .*pos=5 ' 'select across folders'
    $window.Click(841,716)
    Wait-XuanState 'modal=Export .*Selection' 'copy the selection'
    $window.Key(27)
    Wait-XuanState 'selected=2 .*modal=None' 'cancel copy'
    $window.Key(80)
    Wait-XuanState 'selected=2 stars=2 ' 'two independent folder picks'
    $window.Click(270,29)
    Wait-XuanState 'modal=Arrange ' 'filter control beside the folders'
    $window.Click(240,134)
    Wait-XuanState 'count=2 .*modal=Arrange .*filter=Picks' 'filtered list across two folders'
    $window.Click(906,29)
    Wait-XuanState 'count=2 .*modal=Organize' 'directly switch between menus'
    $window.Click(854,160)
    Wait-XuanState 'modal=Sidecars .*scope=List examined=2' 'organize excludes hidden photos'
    $window.Key(27)
    $window.Click(275,29)
    Wait-XuanState 'modal=Arrange ' 'reopen active filters'
    $window.Click(407,79)
    Wait-XuanState 'count=10 .*pos=5 .*filter=All' 'reset retains the current photo'
    $window.Key(27)
    Stop-XuanInteraction
    Start-XuanInteraction -Resume
    Wait-XuanState 'folders=2 count=10 grid=true selected=0 stars=2 rejects=0 pos=5 theme=Light light=true ' 'restart restores both rolls, marks, grid, theme and position'
    Start-Sleep -Milliseconds 290
    $window.Click(323,190)
    $window.Click(323,380,8)
    Wait-XuanState 'selected=2 .*pos=5 ' 'selection after restart'
    $window.Key(46)
    Wait-XuanState 'selected=2 .*modal=Delete .*Selection' 'Delete from grid'
    $window.Click(735,369)
    Wait-XuanState 'modal=Delete .*Selection.*Jpeg' 'only JPEGs from two folders'
    # Only the two synthetic JPEGs created above may be recycled.
    $manifest=Get-Content -LiteralPath "$dataRoot\preferences.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($manifest.folders.Count -ne 2 -or $manifest.folders[0] -ne $first -or $manifest.folders[1] -ne $second -or $process.Path -ne $binary) { throw 'Unexpected test folders' }
    foreach($dir in @($first,$second)) {
        if ((Get-FileHash -LiteralPath "$dir\$stem.JPG").Hash -ne (Get-FileHash -LiteralPath $icon.FullName).Hash) {throw 'Fixture mismatch'}
    }
    if ($CheckRecycle) {
        $window.Click(740,505)
        Wait-XuanState 'folders=2 count=10 grid=true selected=0 stars=2 .*modal=None' 'partial deletion preserved both RAW files and picks'
        $shell=New-Object -ComObject Shell.Application
        $bin=$shell.NameSpace(10)
        foreach($dir in @($first,$second)) {
            if ((Test-Path -LiteralPath "$dir\$stem.JPG") -or !(Test-Path -LiteralPath "$dir\$stem.ARW")) {throw 'Incorrect partial delete'}
            $matchesInBin=@($bin.Items() | Where-Object {($_.Name -eq "$stem.JPG" -or $_.Name -eq $stem) -and ($bin.GetDetailsOf($_,1) -eq $dir)})
            if ($matchesInBin.Count -ne 1 -or (Get-FileHash -LiteralPath $matchesInBin[0].Path).Hash -ne (Get-FileHash -LiteralPath $icon.FullName).Hash) {throw 'Fixture not in recycle bin'}
            $testOutput=(New-Item -ItemType Directory -Path "$dir\verified").FullName
            $shell.NameSpace($testOutput).MoveHere($matchesInBin[0],0x614)
        }
        Write-Output 'OK verified both generated JPEGs in Recycle Bin'
    } else {
        $window.Key(27)
        Wait-XuanState 'selected=2 .*modal=None' 'cancel preserved both pairs'
    }
    Stop-XuanInteraction
    if ($LegacyProfile -and (Test-Path -LiteralPath "$profileDir\Xuan\PhotoBrowser")) {throw 'Created a second profile on upgrade'}
    Write-Output 'All native interaction checks passed'
} finally {
    Stop-XuanInteraction
    if ($desktop) { $desktop.Dispose() }
    $env:LOCALAPPDATA=$oldLocal
    $env:TEMP=$oldTemp
    $env:TMP=$oldTmp
    $env:XUAN_PROFILE=$oldProfile
    Pop-Location
}
