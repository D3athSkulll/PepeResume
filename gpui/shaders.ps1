# Compiles GPUI's Windows shaders with the compiler DLL that ships with Windows, so the Windows SDK is not needed.
# Run again after updating GPUI:  powershell -ExecutionPolicy Bypass -File shaders.ps1
$ErrorActionPreference = 'Stop'
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Fx {
  [DllImport("d3dcompiler_47.dll", CharSet=CharSet.Unicode)] public static extern int D3DCompileFromFile(string file, IntPtr defines, IntPtr include, [MarshalAs(UnmanagedType.LPStr)] string entry, [MarshalAs(UnmanagedType.LPStr)] string target, uint f1, uint f2, out IntPtr code, out IntPtr errors);
  [DllImport("d3dcompiler_47.dll", CharSet=CharSet.Unicode)] public static extern int D3DWriteBlobToFile(IntPtr blob, string file, bool overwrite);
}
"@
$src = (Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\gpui_renderer_d3d11-0.3.0\src\shaders.hlsl" | Select-Object -First 1).FullName
$out = Join-Path $PSScriptRoot 'shaders'; New-Item -ItemType Directory -Force $out | Out-Null
foreach ($m in 'quad','opaque_quad','shadow','path_tile','underline','monochrome_sprite','subpixel_sprite','polychrome_sprite') {
  foreach ($s in @('vertex','vs'), @('fragment','ps')) {
    $code = [IntPtr]::Zero; $err = [IntPtr]::Zero
    $r = [Fx]::D3DCompileFromFile($src, [IntPtr]::Zero, [IntPtr]1, "${m}_$($s[0])", "$($s[1])_4_1", 0x8000, 0, [ref]$code, [ref]$err)
    if ($r -ne 0) { throw "${m}_$($s[0]) failed: 0x$('{0:X8}' -f $r)" }
    if ([Fx]::D3DWriteBlobToFile($code, "$out\${m}_$($s[1]).cso", $true) -ne 0) { throw "could not write ${m}" }
  }
}
"$((Get-ChildItem $out -Filter *.cso).Count) shaders written"
