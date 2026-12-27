# Exercise the same setup logic with an isolated app ID, payload directory
# and shortcut destinations. Never register or run the production installer.
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $id=[guid]::NewGuid().ToString('N')
    $root=Join-Path $PWD "target\installer\check-$id"
    $key="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Xuan-Test-$($id)_is1"
    if ((Test-Path -LiteralPath $root) -or (Test-Path -LiteralPath $key)) {throw 'Test identity in use'}
    $version=(Get-Item -LiteralPath 'dist\Xuan.exe').VersionInfo.ProductVersion
    $setup=(& .\tools\build-installer.ps1 -TestId $id | Select-Object -Last 1)
    if ($setup -ne (Join-Path $root "Xuan-Setup-$version-x64.exe") -or
        (Get-Item -LiteralPath $setup).VersionInfo.FileDescription.Trim() -ne "Xuan Test $id") {
        throw 'Refusing to run a non-test installer'
    }

    $target=Join-Path $root '安装测试 & Xuan'
    $viewer=Join-Path $target 'Xuan.exe'
    $guide=Join-Path $target 'QuickStart.txt'
    $library=Join-Path $target 'Xuan.LibRaw.dll'
    $notice=Join-Path $target 'Xuan.LibRaw.txt'
    $uninstaller=Join-Path $target 'unins000.exe'
    $startLink=Join-Path $root 'Test Start Menu\Xuan.lnk'
    $desktopLink=Join-Path $root 'Test Desktop\Xuan.lnk'
    $shell=New-Object -ComObject WScript.Shell

    function Invoke-SetupTest([string]$Name,[string[]]$Options,[switch]$ExpectBlock,[switch]$Remove) {
        $binary=if ($Remove) {$uninstaller} else {$setup}
        $log=Join-Path $root "$Name.log"
        $argv=@('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-',"/LOG=""$log""")
        if (!$Remove) {$argv+='/NOCLOSEAPPLICATIONS'}
        $argv+=$Options
        $p=Start-Process -FilePath $binary -ArgumentList $argv -WindowStyle Hidden -PassThru -Wait
        if (($p.ExitCode -ne 0) -ne $ExpectBlock.IsPresent) {throw "$Name exit $($p.ExitCode) -- $log"}
    }
    function Assert-SetupPayload {
        foreach ($path in @($viewer,$guide,$library,$notice)) {
            $original=Join-Path 'dist' (Split-Path -Leaf $path)
            if ((Get-FileHash -LiteralPath $path).Hash -ne (Get-FileHash -LiteralPath $original).Hash) {
                throw "Payload mismatch for $original"
            }
        }
        $data=Get-ItemProperty -LiteralPath $key
        if ($data.DisplayVersion -ne $version -or $data.InstallLocation.TrimEnd('\') -ne $target -or
            $data.UninstallString.Trim('"') -ne $uninstaller) {throw 'Wrong registered application'}
    }
    function Assert-SetupLink([string]$Path) {
        if (!(Test-Path -LiteralPath $Path) -or $shell.CreateShortcut($Path).TargetPath -ne $viewer) {
            throw "Invalid shortcut: $Path"
        }
    }

    try {
        $portable=Join-Path $root 'Portable'
        New-Item -ItemType Directory -Path $portable | Out-Null
        $other=Join-Path $portable 'Xuan.exe'
        [IO.File]::WriteAllText($other,'portable copy')
        Invoke-SetupTest 'conflict' @("/DIR=""$portable""") -ExpectBlock
        if ([IO.File]::ReadAllText($other) -ne 'portable copy' -or (Test-Path -LiteralPath $key)) {
            throw 'Portable file or registration changed'
        }

        Invoke-SetupTest 'install' @("/DIR=""$target""")
        Assert-SetupPayload
        Assert-SetupLink $startLink
        if (Test-Path -LiteralPath $desktopLink) {throw 'Desktop shortcut should be opt-in'}
        $keep=Join-Path $target 'personal.keep'
        [IO.File]::WriteAllText($keep,'unrelated')
        [IO.File]::WriteAllText($guide,'old guide')
        Invoke-SetupTest 'update' @('/TASKS=desktopicon')
        Assert-SetupPayload
        Assert-SetupLink $startLink
        Assert-SetupLink $desktopLink
        Invoke-SetupTest 'relocate' @("/DIR=""$root\Moved""") -ExpectBlock
        Assert-SetupPayload
        if (Test-Path -LiteralPath "$root\Moved\Xuan.exe") {throw 'Changed the installed folder'}
    } finally {
        if (Test-Path -LiteralPath $uninstaller -PathType Leaf) {
            Invoke-SetupTest 'uninstall' -Remove
        }
    }
    foreach ($path in @($viewer,$guide,$library,$notice,$key,$uninstaller,$desktopLink,$startLink)) {
        if (Test-Path -LiteralPath $path) {throw "Uninstall left $path"}
    }
    if ([IO.File]::ReadAllText($keep) -ne 'unrelated') {throw 'Uninstall removed an unrelated file'}
    Write-Output "PASS Xuan $version - portable conflict, per-user install, both shortcuts, update, path protection, uninstall"
} finally {Pop-Location}
