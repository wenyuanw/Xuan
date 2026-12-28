# Native input regression for Xuan 1.4+. Never accepts a photo path. Uses a
# private desktop, generated bitmap fixtures and a temporary application profile.
param([string]$Binary='target\release\xuan.exe')
. (Join-Path $PSScriptRoot 'bench-common.ps1')

function Wait-CullingState([string]$Pattern,[string]$Label) {
    $watch=[Diagnostics.Stopwatch]::StartNew()
    do {
        if($child.HasExited){throw "Window closed at $Label"}
        if(Test-Path -LiteralPath $log){
            $last=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
            if ($last -match $Pattern -and $last -match 'loading=false busy=false'){
                Write-Output "OK $Label"
                return
            }
        }
        Start-Sleep -Milliseconds 22
    } while ($watch.Elapsed.TotalSeconds -lt 10)
    throw "$Label failed: $last"
}

function Write-CullingBitmap([string]$Path,[int]$Index) {
    $w=256+$Index*4
    $h=160
    $n=$w*$h*3
    $data=[byte[]]::new(54+$n)
    $data[0]=66
    $data[1]=77
    foreach($pair in @(@(2,$data.Length),@(10,54),@(14,40),@(18,$w),@(22,$h),@(26,1572865),@(34,$n))) {
        [BitConverter]::GetBytes([int]$pair[1]).CopyTo($data,[int]$pair[0])
    }
    $pixels=[byte[]]::new($n)
    [Random]::new($Index).NextBytes($pixels)
    $pixels.CopyTo($data,54)
    [IO.File]::WriteAllBytes($Path,$data)
}

Invoke-XuanBenchmark $PSScriptRoot $Binary {
    $samples=(New-Item -ItemType Directory -Path "$root\Samples").FullName
    $env:LOCALAPPDATA="$root\Local"
    $profileDir=(New-Item -ItemType Directory -Path "$env:LOCALAPPDATA\Xuan\PhotoBrowser" -Force).FullName
    '{"pace":"Fast","theme":"Dark"}' | Set-Content -LiteralPath "$profileDir\preferences.json" -Encoding ASCII
    1..36 | ForEach-Object {Write-CullingBitmap "$samples\sample-$_.bmp" ([Math]::Min(35,$_))}
    $before=Get-ChildItem -LiteralPath $samples -File |Get-FileHash |Select-Object -ExpandProperty Hash
    foreach ($pass in 1..2) {
        $child=$desktop.StartViewer($exe,$samples)
        $handle=[XuanNativeTests.Window]::new($child.Id,$desktop.DangerousGetHandle())
        $log=Join-Path $root "xuan-actions-$($child.Id).log"
        Show-XuanTestWindow
        $handle.Resize(1200,760)
        Wait-CullingState 'folders=1 count=36 grid=false' "open pass $pass"
        if($pass -eq 1){
            # The last two generated files are identical, including their full
            # bitmap headers. Exercise exact copies separately from previews.
            $handle.Click(900,29)
            Wait-CullingState 'modal=Organize ' 'organize before exact comparison'
            $handle.Click(850,262)
            Wait-CullingState 'duplicates=Single/Setup' 'choose exact comparison scope'
            $handle.Key(13)
            Wait-CullingState 'rejects=0 .*duplicates=Single/None groups=1 ' 'one exact group without any automatic mark'
            $handle.Key(90)
            Wait-CullingState 'duplicates=Single/Preview' 'inspect duplicate preview'
            $handle.Key(27)
            Wait-CullingState 'duplicates=Single/None' 'return from enlarged preview'
            $handle.Click(1020,540)
            Wait-CullingState 'rejects=1 .*duplicates=Complete/None' 'mark one redundant copy'
            $handle.Click(1080,738)
            Wait-CullingState 'rejects=1 .*duplicates=Marked/None' 'review only this run of rejected duplicates'
            $handle.Click(903,740)
            Wait-CullingState 'rejects=0 .*duplicates=Single/None' 'undo exact mark'
            $handle.Click(658,29)
            Wait-CullingState 'duplicates=Bulk/None' 'batch duplicate review'
            $handle.Click(26,132)
            Wait-CullingState 'checked=1' 'select duplicate groups'
            $handle.Click(1110,688)
            Wait-CullingState 'rejects=0 .*duplicates=Bulk/Confirm' 'batch review before changes'
            $handle.Key(27)
            Wait-CullingState 'rejects=0 .*duplicates=Bulk/None .*checked=1' 'cancel and preserve batch selection'
            $handle.Click(1110,688)
            Wait-CullingState 'rejects=0 .*duplicates=Bulk/Confirm' 'review batch again'
            $handle.Click(764,477)
            Wait-CullingState 'rejects=1 .*duplicates=Complete/None' 'confirm duplicate batch'
            $handle.Click(903,740)
            Wait-CullingState 'rejects=0 .*duplicates=Bulk/None' 'undo whole duplicate batch'
            $handle.Key(27)
            Wait-CullingState 'rejects=0 pos=0 .*modal=None ' 'return to original album position'
            $handle.Key(83)
            Wait-CullingState 'pos=(?:[7-9]|1\d) .*scan=true speed=12' 'playback'
            [void]$handle.Send(0x100,8,1)
            Wait-CullingState 'scan=true .*rewind=true' 'hold Backspace to rewind'
            Start-Sleep -Milliseconds 320
            [void]$handle.Send(0x101,8,0)
            Wait-CullingState 'scan=true .*rewind=false' 'release to resume'
            $handle.Key(83)
            Wait-CullingState 'scan=false .*recent=6 ' 'six distinct submitted previews'
            $handle.Key(27)
            Wait-CullingState 'recent=0 ' 'dismiss history'
            $handle.Key(36)
            $handle.Key(80)
            Wait-CullingState 'stars=1 rejects=0 pos=0 .*todo=35' 'pick first'
            $handle.Key(71)
            Wait-CullingState 'grid=true .*grid_ready=true' 'first grid'
            $handle.Click(92,389)
            Wait-CullingState 'count=35 .*filter=Unmarked' 'only unmarked'
            $handle.Key(88)
            Wait-CullingState 'count=34 .*rejects=1 .*todo=34' 'remove from unmarked'
            $handle.Click(92,270)
            Wait-CullingState 'count=36 .*filter=All' 'restore all'
            $handle.Key(79)
            Wait-CullingState 'modal=Arrange' 'arrange menu'
            $handle.Click(260,281)
            Wait-CullingState 'modal=Sort ' 'open sort choices'
            $handle.Click(260,198)
            Wait-CullingState 'order=Taken .*indexed=36 ' 'asynchronous date sort'
            $handle.Key(79)
            Wait-CullingState 'modal=Arrange' 'reopen arrange menu'
            $handle.Click(260,281)
            Wait-CullingState 'modal=Sort ' 'reopen sort choices'
            $handle.Click(260,274)
            Wait-CullingState 'order=Size ' 'sort by size'
            $handle.Key(36)
            $handle.Key(53)
            Wait-CullingState 'stars=1 rejects=1 pos=0 .*rating=5 min_rating=0' 'rate a pick'
            $handle.Key(39)
            $handle.Key(51)
            Wait-CullingState 'stars=1 rejects=1 pos=1 .*rating=3 min_rating=0' 'rate a reject independently'
            $handle.Key(79)
            Wait-CullingState 'modal=Arrange' 'rating menu'
            $handle.Click(308,190)
            Wait-CullingState 'count=1 .*rating=5 min_rating=4' 'at least four stars'
            Wait-CullingState 'modal=Arrange' 'keep filter menu open to refine'
            $handle.Click(218,132)
            Wait-CullingState 'count=1 .*filter=Picks .*min_rating=4' 'intersect picks with four stars'
            $handle.Click(262,242)
            Wait-CullingState 'modal=Parameters' 'shooting conditions from filters'
            $handle.Key(56)
            $handle.Key(32)
            $handle.Key(13)
            Wait-CullingState 'count=1 .*filter=Picks .*min_rating=4 .*view=Exif' 'format refines both existing filters'
            $handle.Key(68)
            Wait-CullingState 'modal=Parameters' 'reopen active parameters'
            $handle.Key(46)
            $handle.Key(13)
            Wait-CullingState 'count=1 .*filter=Picks .*min_rating=4 .*view=All' 'clearing parameters keeps both filters'
            $handle.Key(79)
            Wait-CullingState 'modal=Arrange' 'return to refined filters'
            $handle.Click(159,132)
            Wait-CullingState 'count=1 .*filter=All .*min_rating=4' 'all flags preserves star threshold'
            $handle.Click(391,190)
            Wait-CullingState 'count=36 .*min_rating=0' 'all ratings'
            $handle.Click(260,281)
            Wait-CullingState 'modal=Sort' 'sort by stars'
            $handle.Click(260,312)
            Wait-CullingState 'order=Rating desc=true .*rating=5 ' 'highest rating first'
            $handle.Key(71)
            Wait-CullingState 'grid=false .*order=Rating' 'return to viewer'
            $handle.Key(77)
            Wait-CullingState 'modal=Sidecars .*xmp=Some\(\(0, 2\)\)' 'sidecar preview'
            $handle.Click(767,494)
            Wait-CullingState 'modal=SaveStars ' 'confirm scope'
            if(Get-ChildItem -LiteralPath $samples -Filter '*.xmp'){throw 'Unconfirmed XMP write'}
            $handle.Key(13)
            Wait-CullingState 'busy=false modal=None .*xmp=None' 'export sidecars'
            $xml=Get-ChildItem -LiteralPath $samples -Filter '*.xmp'
            if ($xml.Count -ne 2 -or !(Select-String -LiteralPath $xml.FullName -Pattern 'xmp:Rating="-1"') -or !(Select-String -LiteralPath $xml.FullName -Pattern 'xmp:Rating="5"')){throw 'Missing XMP values'}
            $handle.Key(50)
            Wait-CullingState 'rating=2 ' 'new local score'
            $handle.Key(77)
            Wait-CullingState 'modal=Sidecars .*xmp=Some\(\(1, 1\)\)' 'review XMP changes'
            $handle.Click(647,494)
            Wait-CullingState 'modal=ReadStars ' 'verify import'
            $handle.Key(13)
            Wait-CullingState 'modal=None .*rating=5 .*xmp=None' 'XMP round trip'
        } else {
            Wait-CullingState 'stars=1 rejects=1 .*order=Rating .*rating=5 ' 'restore marks, ratings and order'
            $handle.Key(68)
            Wait-CullingState 'modal=Parameters .*indexed=36' 'on-demand EXIF index'
            $handle.Key(56)
            $handle.Key(32)
            $handle.Key(13)
            Wait-CullingState 'count=36 .*modal=None .*view=Exif' 'filter by file kind'
            $handle.Key(68)
            $handle.Key(46)
            $handle.Key(27)
            Wait-CullingState 'modal=None .*view=Exif' 'cancel changes to filters'
            $handle.Key(8)
            Wait-CullingState 'modal=None .*view=All' 'leave EXIF scope without analysis'
            $handle.Key(71)
            Wait-CullingState 'grid=true .*grid_hits=[1-9]\d* grid_ready=true' 'read persistent thumbnails'
            Wait-CullingState 'grid_ready=true .*tiles=\d+,\d+,\d+,\d+' 'settled grid hit targets'
            $state=[regex]::Matches((Read-XuanLog $log),'(?m)^state .*')[-1].Value
            if($state -notmatch 'tiles=(\d+),(\d+),(\d+),(\d+)'){throw 'Grid changed before selection'}
            $handle.Click([double]$Matches[1],[double]$Matches[2])
            $handle.Click([double]$Matches[3],[double]$Matches[4],8)
            Wait-CullingState 'selected=2 ' 'select two photos'
            $handle.Key(52)
            Wait-CullingState 'selected=2 .*rating=4 ' 'batch rate with two flags intact'
            $handle.Click(92,270)
            $handle.Key(79)
            Wait-CullingState 'modal=Arrange' 'verify batch rating'
            $handle.Click(308,190)
            Wait-CullingState 'count=2 .*stars=1 rejects=1 .*rating=4 min_rating=4' 'exactly two photos at four stars'
            $handle.Key(66)
            Wait-CullingState 'modal=Assist .*inspecting=false .*measured=None' 'local analysis opt-in'
            $handle.Key(13)
            $handle.Key(32)
            Wait-CullingState 'modal=Assist .*inspecting=true paused=true' 'pause a live analysis'
            $handle.Key(32)
            Wait-CullingState 'modal=Assist .*measured=Some\(36\)' 'resume and analyse fixture previews'
            $handle.Key(55)
            Wait-CullingState 'count=2 .*grid=true .*view=Copies' 'find two identical previews'
            $handle.Key(66)
            Wait-CullingState 'modal=Assist ' 'open results'
            $handle.Key(50)
            Wait-CullingState 'count=1 .*view=Similar' 'collapse duplicate group'
            $handle.Key(13)
            Wait-CullingState 'count=2 .*grid=true .*view=Match\(0\)' 'expand to members'
            $handle.Key(67)
            Wait-CullingState 'count=2 .*compare=true .*view=Match\(0\)' 'compare best and next'
            $handle.Key(8)
            Wait-CullingState 'count=1 .*grid=true .*view=Similar' 'back to covers'
            $handle.Key(8)
            Wait-CullingState 'count=36 .*stars=1 rejects=1 .*view=All' 'analysis never marks or deletes'
            $handle.Key(66)
            $handle.Key(50)
            Wait-CullingState 'count=1 .*view=Similar' 'reopen group'
            $handle.Key(67)
            Wait-CullingState 'count=2 .*stars=0 rejects=0 .*compare=true .*view=Match\(0\)' 'compare directly from cover'
            $handle.Key(75)
            Wait-CullingState 'count=2 .*stars=1 rejects=1 .*compare=true .*view=Match\(0\)' 'choose one member with K'
            $handle.Key(8)
            Wait-CullingState 'count=1 .*stars=1 rejects=0 .*view=Similar' 'chosen photo becomes group cover'
            $handle.Key(66)
            $handle.Key(82)
            Wait-CullingState 'count=36 .*stars=2 rejects=2 .*modal=Assist .*measured=None .*view=All' 'clear analysis but preserve decisions'
            $handle.Key(69)
            $handle.Key(13)
            Wait-CullingState 'modal=Assist .*measured=Some\(36\)' 'rerun without eye inference'
            $handle.Key(27)
            Wait-CullingState 'count=36 .*stars=2 rejects=2 .*modal=None ' 'no implicit changes after rerun'
        }
        Stop-XuanBenchmark
    }
    $after=Get-ChildItem -LiteralPath $samples -File -Filter '*.bmp' |Get-FileHash |Select-Object -ExpandProperty Hash
    if(Compare-Object $before $after){throw 'A sample changed'}
    Write-Output 'OK originals intact'
}
