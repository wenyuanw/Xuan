# Bundle the release EXE, decoder and guides. Run build.ps1 -Installer
# to refresh the application first. TestId selects an isolated installer test identity.
param(
    [ValidatePattern('^[0-9a-f]{32}$')][string]$TestId
)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $iscc=$env:XUAN_ISCC
    if (!$iscc) {
        $command=Get-Command 'ISCC.exe' -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        $iscc=@(
            $command.Source
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
            (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
        ) | Where-Object {$_ -and (Test-Path -LiteralPath $_ -PathType Leaf)} | Select-Object -First 1
    }
    if (!$iscc -or !(Test-Path -LiteralPath $iscc -PathType Leaf)) {
        throw 'Install Inno Setup 6.7.3 (or newer 6.x), or set XUAN_ISCC to the full path to ISCC.exe.'
    }
    & .\tools\prepare-libraw.ps1 -Destination dist
    $exe=Get-Item -LiteralPath 'dist\Xuan.exe'
    $version=$exe.VersionInfo.ProductVersion
    if ($exe.VersionInfo.ProductName -ne 'Xuan' -or $version -notmatch '^\d+\.\d+\.\d+$') {
        throw 'Invalid Xuan release version.'
    }
    if (!(Test-Path -LiteralPath 'dist\QuickStart.txt' -PathType Leaf)) {throw 'Missing quick start guide.'}

    # The 256 px entry is already a transparent PNG. Reuse the exact bytes
    # rather than encoding a second high-resolution copy of the logo.
    $staging=(New-Item -ItemType Directory -Force -Path 'target\installer').FullName
    $ico=[IO.File]::ReadAllBytes((Resolve-Path -LiteralPath 'assets\xuan-a5.ico').Path)
    $png=$null
    for($i=0; $i -lt [BitConverter]::ToUInt16($ico,4); $i++){
        $p=6+16*$i
        if ($ico[$p] -or $ico[$p+1]) {continue}
        $length=[BitConverter]::ToUInt32($ico,$p+8)
        $offset=[BitConverter]::ToUInt32($ico,$p+12)
        if ($offset+$length -gt $ico.Length -or $length -lt 8) {throw 'Invalid icon entry'}
        $png=[byte[]]::new($length)
        [Array]::Copy($ico,$offset,$png,0,$length)
        break
    }
    if (!$png -or [BitConverter]::ToString($png,0,8) -ne '89-50-4E-47-0D-0A-1A-0A') {throw 'Missing 256 px PNG'}
    [IO.File]::WriteAllBytes((Join-Path $staging 'xuan.png'),$png)
    $out=(Get-Item -LiteralPath 'dist').FullName
    $options=@('/Q')
    if ($TestId) {
        $out=(New-Item -ItemType Directory -Force -Path "$staging\check-$TestId").FullName
        $options+="/DXuanSetupTest=$TestId"
    }
    & $iscc @options "/O$out" 'installer\Xuan.iss'
    if ($LASTEXITCODE) {throw "ISCC failed with exit code $LASTEXITCODE"}
    $result=Get-Item -LiteralPath (Join-Path $out "Xuan-Setup-$version-x64.exe")
    if ($result.VersionInfo.ProductName.Trim() -ne 'Xuan' -or $result.VersionInfo.FileVersion.Trim() -ne "$version.0") {
        throw 'Installer identity mismatch'
    }
    Write-Output $result.FullName
} finally {Pop-Location}
