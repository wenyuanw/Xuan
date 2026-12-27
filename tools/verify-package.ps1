# Validate the actual shipped resources without executing any code from the PE.
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    if (!('XuanNativeTests.Resources' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace XuanNativeTests {
public static class Resources {
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryEx(string path, IntPtr file, uint flags);
    [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr mod);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindResource(IntPtr mod,IntPtr name,IntPtr type);
    [DllImport("kernel32.dll")] static extern IntPtr LoadResource(IntPtr mod,IntPtr info);
    [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr mod,IntPtr info);
    [DllImport("kernel32.dll")] static extern IntPtr LockResource(IntPtr data);
    public static byte[] Read(IntPtr mod,int kind,int name) {
        var info=FindResource(mod,(IntPtr)name,(IntPtr)kind);
        if(info==IntPtr.Zero) throw new Exception("Missing resource "+kind+"/"+name);
        var data=LockResource(LoadResource(mod,info));
        if(data==IntPtr.Zero) throw new Exception("Failed to load resource");
        var bytes=new byte[SizeofResource(mod,info)];
        Marshal.Copy(data,bytes,0,bytes.Length);
        return bytes;
    }
}
}
'@
    }
    $exe=Get-Item -LiteralPath 'dist\Xuan.exe'
    $notices=Get-Content -LiteralPath 'dist\QuickStart.txt' -Encoding UTF8 -Raw
    $version = $exe.VersionInfo.ProductVersion
    if ($version -notmatch '^(\d+\.\d+)\.\d+$' -or !$notices.StartsWith("Xuan $($Matches[1]) ")) {throw "Version mismatch in guide ($version)"}
    foreach ($needle in @('Shiqi Yu','Google LLC','Apache License')){
        if(!$notices.Contains($needle)){throw "Missing notice for $needle"}
    }
    $known=@{
        'dist\Xuan.LibRaw.dll'='2C4DF36D9011267FD3FFD5C23E80D69D5F42C3D503F03AC02448F5C8A7FE0FA2'
        'assets\models\yunet.onnx'='8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4'
        'assets\models\face-landmarks.onnx'='7d6e82dee82a1dca5fbddb282b3cc74571833a530de317fc22ae325c3358beeb'
    }
    foreach ($name in $known.Keys) {
        if ((Get-FileHash -LiteralPath $name).Hash -ne $known[$name]){throw "Wrong vendor asset $name"}
    }
    $raw=[IO.File]::ReadAllBytes($exe.FullName)
    $strings=[Text.Encoding]::UTF8.GetString($raw).Replace([string][char]0,'')
    if ($strings.Contains('XUAN_STALL_TEST')) {throw 'Benchmark-only code present in a release'}
    Write-Output 'OK guide version, notices, vendor file hashes and release configuration'
    $project=(Split-Path -Parent $PSScriptRoot).TrimEnd('\') + '\'
    if ($strings -match '[A-Z]:[\\/]Users[\\/]' -or $strings -match [Regex]::Escape($project)) {
        throw 'Build-machine path embedded in EXE. Rebuild with build.ps1.'
    }
    Write-Output 'OK no local Windows user paths in the executable'
    if($exe.VersionInfo.ProductName -cne 'Xuan' -or $exe.VersionInfo.OriginalFilename -cne $exe.Name){throw 'Incorrect EXE identity'}
    $mod=[XuanNativeTests.Resources]::LoadLibraryEx($exe.FullName,[IntPtr]::Zero,0x22)
    if ($mod -eq [IntPtr]::Zero){throw 'Could not open executable resources'}
    try {
        $ico=[IO.File]::ReadAllBytes((Resolve-Path -LiteralPath 'assets\xuan-a5.ico').Path)
        $group=[XuanNativeTests.Resources]::Read($mod,14,1)
        $count=[BitConverter]::ToUInt16($ico,4)
        if($count -ne 12 -or $count -ne [BitConverter]::ToUInt16($group,4)){throw 'Incomplete executable icon group'}
        for($i=0;$i -lt $count;$i++){
            $src=6+16*$i
            $dst=6+14*$i
            if([Convert]::ToBase64String($ico,$src,12) -cne [Convert]::ToBase64String($group,$dst,12)){throw "Icon entry $i"}
            $n=[BitConverter]::ToInt32($ico,$src+8)
            $pos=[BitConverter]::ToInt32($ico,$src+12)
            $id=[BitConverter]::ToUInt16($group,$dst+12)
            $data=[XuanNativeTests.Resources]::Read($mod,3,$id)
            if([Convert]::ToBase64String($ico,$pos,$n) -cne [Convert]::ToBase64String($data)){throw "Icon payload $i"}
        }
        Write-Output "OK $count matching Xuan A5 icons"
    } finally {[void][XuanNativeTests.Resources]::FreeLibrary($mod)}
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath 'dist\Xuan-Windows-x64.zip').Path)
    try {
        if($archive.Entries.Count -ne 4){throw 'Unexpected files in package'}
        foreach ($name in @('Xuan.exe','QuickStart.txt','Xuan.LibRaw.dll','Xuan.LibRaw.txt')){
            $entry=$archive.GetEntry($name)
            if (!$entry){throw "Missing $name"}
            $stream=$entry.Open()
            try {
                if((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath "dist\$name").Hash){throw "Mismatch for $name"}
            } finally {$stream.Dispose()}
        }
    } finally {$archive.Dispose()}
    Write-Output "OK Xuan $($exe.VersionInfo.FileVersion) and the offline decoder and guides match the package"
} finally {Pop-Location}
