param([switch]$Tests, [switch]$SetupOnly, [switch]$Package, [switch]$Installer)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    # Windows GNU needs dlltool for raw-dylib. Rust's LLVM distribution
    # includes a multicall llvm-ar, so no system MinGW or MSVC is required.
    $rustRoot = (rustc --print sysroot)
    if ($LASTEXITCODE -ne 0) { throw "Rust toolchain missing" }
    $llvm = Join-Path $rustRoot 'lib\rustlib\x86_64-pc-windows-gnu\bin'
    # Leave target creation to Cargo so it can write CACHEDIR.TAG. Keep the
    # local toolchain usable after cargo clean, including --target-dir.
    $tools = Join-Path $PSScriptRoot '.cargo\xuan-llvm'
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    foreach ($file in @('llvm-ar.exe','libgcc_s_seh-1.dll','libwinpthread-1.dll')) {
        $name = if ($file -eq 'llvm-ar.exe') {'llvm-dlltool.exe'} else {$file}
        $src = Get-Item -LiteralPath (Join-Path $llvm $file)
        $dst = Join-Path $tools $name
        if (!(Test-Path -LiteralPath $dst) -or (Get-Item -LiteralPath $dst).LastWriteTimeUtc -ne $src.LastWriteTimeUtc) {
            Copy-Item -LiteralPath $src.FullName -Destination $dst
        }
    }
    # Rust embeds source locations from dependencies in panic messages. Keep
    # the builder's user name and checkout paths out of distributed programs.
    $cargoHome = if ($env:CARGO_HOME) { [IO.Path]::GetFullPath($env:CARGO_HOME) } else { Join-Path $HOME '.cargo' }
    $flags = @(
        '-C', ('dlltool=' + (Join-Path $tools 'llvm-dlltool.exe')),
        '-C', 'linker=rust-lld', '-C', 'linker-flavor=ld.lld',
        '-C', 'link-arg=--no-insert-timestamp',
        '--remap-path-scope=macro,object,debuginfo',
        "--remap-path-prefix=$cargoHome=/cargo",
        "--remap-path-prefix=$PSScriptRoot=/xuan"
    )
    $config = "# Xuan local LLVM path" + [Environment]::NewLine + "[target.x86_64-pc-windows-gnu]" + [Environment]::NewLine + 'rustflags = ' + (ConvertTo-Json -InputObject $flags -Compress)
    $path = Join-Path $PSScriptRoot '.cargo\config.toml'
    if (!(Test-Path -LiteralPath $path) -or (Get-Content -LiteralPath $path -First 1) -in @('# Xuan local LLVM path','# Luma local LLVM path')) {
        [IO.File]::WriteAllText($path, $config, [Text.UTF8Encoding]::new($false))
    }
    if ($SetupOnly) { return }
    if ($Tests) {
        cargo test --locked
        if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    }
    cargo build --release --locked --bin xuan
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
    # A running, byte-identical portable build can stay open while packaging.
    $binary='target\release\xuan.exe'
    $portable='dist\Xuan.exe'
    if (!(Test-Path -LiteralPath $portable) -or
        (Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath $portable).Hash) {
        Copy-Item -LiteralPath $binary -Destination $portable -Force
    }
    Write-Output (Resolve-Path -LiteralPath 'dist\Xuan.exe').Path
    $guide = Get-Content -LiteralPath 'QuickStart.txt' -Encoding UTF8 -Raw
    $guide += "`n`n--- Third-party model notices ---`n"
    $guide += "YuNet detector - OpenCV Zoo. Face Landmarker - Copyright Google LLC, MediaPipe, ONNX conversion by senty-au.`n"
    foreach($name in @('YuNet','MediaPipe')){
        $guide += "`n$name`n" + (Get-Content -LiteralPath "assets\models\$name-LICENSE.txt" -Encoding UTF8 -Raw)
    }
    $out = Join-Path $PSScriptRoot 'dist\QuickStart.txt'
    [IO.File]::WriteAllText($out, ($guide -replace '\r?\n', "`r`n"), [Text.UTF8Encoding]::new($true))
    if ($Package) {
        & .\tools\prepare-libraw.ps1 -Destination dist
        # Whitelist the deliverables. Test screenshots may contain private photos.
        $archive = Join-Path $PSScriptRoot 'dist\Xuan-Windows-x64.zip'
        Compress-Archive -LiteralPath @('dist\Xuan.exe', $out,'dist\Xuan.LibRaw.dll','dist\Xuan.LibRaw.txt') -DestinationPath $archive -Force
        Write-Output $archive
    }
    if ($Installer) { & .\tools\build-installer.ps1 }
} finally {
    Pop-Location
}
