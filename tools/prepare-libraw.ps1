# Stage the vendor's unmodified x64 DLL, copyright and CDDL source notice.
# Packaging is reproducible without a network if XUAN_LIBRAW_ZIP points at
# the same verified upstream archive. The viewer never downloads libraries.
param([Parameter(Mandatory=$true)][string]$Destination)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$name='LibRaw-0.22.3-Win64.zip'
$url="https://www.libraw.org/data/$name"
$hash='4E2213A0B10E32199A30B9114A61376CDB40F94DF861262B4A6DCA659701276B'
$lib='2C4DF36D9011267FD3FFD5C23E80D69D5F42C3D503F03AC02448F5C8A7FE0FA2'
$vendor=Join-Path (Split-Path -Parent $PSScriptRoot) 'target\vendor'
$archive=$env:XUAN_LIBRAW_ZIP
if (!$archive){
    $archive=Join-Path $vendor $name
    if(!(Test-Path -LiteralPath $archive)){
        New-Item -ItemType Directory -Force -Path $vendor |Out-Null
        $tmp=Join-Path $vendor "$name.$PID.download"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $tmp -TimeoutSec 150
        if((Get-FileHash -LiteralPath $tmp).Hash -ne $hash){throw 'Unexpected LibRaw archive'}
        Move-Item -LiteralPath $tmp -Destination $archive
    }
}
if((Get-FileHash -LiteralPath $archive).Hash -ne $hash){throw 'LibRaw archive hash mismatch'}
$dest=(New-Item -ItemType Directory -Force -Path $Destination).FullName
$zip=[IO.Compression.ZipFile]::OpenRead((Get-Item -LiteralPath $archive).FullName)
try {
    $dll=$zip.GetEntry('LibRaw-0.22.3/bin/libraw.dll')
    $target=Join-Path $dest 'Xuan.LibRaw.dll'
    if(!(Test-Path -LiteralPath $target) -or (Get-FileHash -LiteralPath $target).Hash -ne $lib) {
        [IO.Compression.ZipFileExtensions]::ExtractToFile($dll,$target,$true)
    }
    if((Get-FileHash -LiteralPath $target).Hash -ne $lib){throw 'LibRaw binary hash mismatch'}
    $text="Xuan includes LibRaw 0.22.3 under CDDL 1.0. The original Windows x64 library is unmodified."
    $text+="`nThe corresponding full sources and binary are available at $url"
    foreach($file in @('COPYRIGHT','LICENSE.CDDL')){
        $reader=[IO.StreamReader]::new($zip.GetEntry("LibRaw-0.22.3/$file").Open())
        try {$text+="`n`n"+$reader.ReadToEnd()} finally {$reader.Dispose()}
    }
    [IO.File]::WriteAllText((Join-Path $dest 'Xuan.LibRaw.txt'),$text,[Text.UTF8Encoding]::new($false))
} finally {$zip.Dispose()}
