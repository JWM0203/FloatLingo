# PowerShell 7 x64. This test uses a disposable settings folder and sends messages only to its own app.
param([Parameter(Mandatory)][string]$Binary)
if (Get-Process -Name FloatLingo -ErrorAction SilentlyContinue) { throw 'Close FloatLingo before running the smoke test.' }
$env:FLOATLINGO_HOME = Join-Path ([IO.Path]::GetTempPath()) ('FloatLingo-test-' + [guid]::NewGuid().ToString('N'))
$ErrorActionPreference='Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class MiniProbe {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int left, top, right, bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R a);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(Enum proc,IntPtr tag);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    public delegate bool Enum(IntPtr hwnd,IntPtr param);
    public static void Click(IntPtr h,IntPtr pos,int down,int ctrl){
   PostMessage(h,512,IntPtr.Zero,IntPtr.Subtract(pos,1));
   PostMessage(h,(uint)down,(IntPtr)ctrl,pos);
   PostMessage(h,512,(IntPtr)ctrl,pos);
   PostMessage(h,(uint)(down+1),IntPtr.Zero,pos);
}
public static IntPtr Own(int id){
      IntPtr a=IntPtr.Zero; EnumWindows((h,b)=>{int x;GetWindowThreadProcessId(h,out x);if(x==id && IsWindowVisible(h)){a=h;return false;}return true;},IntPtr.Zero);return a;
    }
}
'@
$null=[MiniProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
function Read-MiniShape([string]$label,[int]$width,[int]$height){
 $rc=[MiniProbe+R]::new()
 $null=[MiniProbe]::GetWindowRect($idWin,[ref]$rc)
 $x=$rc.right-$rc.left; $y=$rc.bottom-$rc.top
 "$label -> $x by $y"
 if([math]::Abs($x-$width*$dpiFactor) -gt 1.5 -or [math]::Abs($y-$height*$dpiFactor) -gt 1.5){throw "Unexpected size in $label"}
}
function Send-SamplePoint([int]$x,[int]$y,[switch]$Right){
 $pos=[IntPtr](([int]($y*$dpiFactor) -shl 16) + [int]($x*$dpiFactor))
 if ($Right) {$down=516;$ctrl=2} else {$down=513;$ctrl=1}
 [MiniProbe]::Click($idWin,$pos,$down,$ctrl)
 Start-Sleep -Milliseconds 255
}
$exePath=(Resolve-Path -LiteralPath $Binary).Path
$proc=Start-Process -WindowStyle Hidden -PassThru -FilePath $exePath
try{
 Start-Sleep -Milliseconds 1260
 $idWin=[MiniProbe]::Own($proc.Id)
 if ($idWin -eq [IntPtr]::Zero){throw 'UI not visible'}
 $dpiFactor=[MiniProbe]::GetDpiForWindow($idWin)/96
 Read-MiniShape 'dot' 40 40
 $proc.Refresh()
 $begin=$proc.TotalProcessorTime.TotalMilliseconds
 Start-Sleep -Milliseconds 950
 $proc.Refresh()
 "working set MiB = "+[Math]::Round($proc.WorkingSet64 / 1MB,1)
 "private MiB = "+[Math]::Round($proc.PrivateMemorySize64 / 1MB,1)
 "idle CPU ms per 950ms = "+($proc.TotalProcessorTime.TotalMilliseconds-$begin)
 Send-SamplePoint 20 20; Read-MiniShape 'tools' 44 202
 Send-SamplePoint 23 62; Read-MiniShape 'editor' 356 216
 Send-SamplePoint 294 182; Read-MiniShape 'empty input blocked' 356 216
 Send-SamplePoint 329 23; Read-MiniShape 'dot' 40 40
 Send-SamplePoint 20 20; Send-SamplePoint 20 154; Read-MiniShape 'audio confirmation' 356 216
 Send-SamplePoint 278 183; Read-MiniShape 'no credentials' 372 402
 Send-SamplePoint 257 373; Read-MiniShape 'back' 356 216
 Send-SamplePoint 192 187; Read-MiniShape 'dot' 40 40
 Send-SamplePoint 20 20 -Right; Read-MiniShape 'menu' 190 176
 Send-SamplePoint 49 58; Read-MiniShape 'settings' 372 402
 Send-SamplePoint 134 109; Send-SamplePoint 316 376; Read-MiniShape 'save' 40 40
 if(!(Test-Path -LiteralPath "$env:FLOATLINGO_HOME/settings.dpapi")){throw 'No saved settings'}
 Send-SamplePoint 20 20 -Right; Send-SamplePoint 48 87; Read-MiniShape 'pause' 40 40
 Send-SamplePoint 20 20 -Right; Send-SamplePoint 66 151
 if(!$proc.WaitForExit(2000)){throw 'Exit failed'}
 if($proc.ExitCode -ne 0){throw 'Bad exit code'}
 'Clean exit'
}finally{
 if(!$proc.HasExited){$null=[MiniProbe]::PostMessage($idWin,16,0,0);if(!$proc.WaitForExit(1000)){$proc.Kill()}}
}
