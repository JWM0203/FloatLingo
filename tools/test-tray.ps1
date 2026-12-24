# PowerShell 7, interactive Windows session. All window messages target the test process.
param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference='Stop'
if (Get-Process -Name FloatLingo -ErrorAction SilentlyContinue){throw 'Close FloatLingo before this test.'}
$env:FLOATLINGO_HOME = Join-Path ([IO.Path]::GetTempPath()) ('FloatLingo-Tray-' + [Guid]::NewGuid())
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class TrayQA {
    public delegate bool EnumProc(IntPtr h,IntPtr context);
    [StructLayout(LayoutKind.Sequential)] public struct R {public int left,top,right,bottom;}
    [StructLayout(LayoutKind.Sequential)] public struct Identifier { public uint size; public IntPtr hwnd;public uint id;public Guid guid;}
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc,IntPtr tag);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out int pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,StringBuilder s,int n);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out R r);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder text,int limit);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,IntPtr l,uint flags,uint timeout,out IntPtr result);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetMenuString(IntPtr h,uint i,StringBuilder s,int n,uint flags);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern uint RegisterWindowMessage(string text);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h,int a,out int result,int size);
    [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref Identifier icon,out R rect);
    public static bool Registered(IntPtr h) {
        var i=new Identifier{hwnd=h,id=1,size=(uint)Marshal.SizeOf(typeof(Identifier))};
        R r; if(Shell_NotifyIconGetRect(ref i,out r)>=0 && r.right>r.left) return true;
        // A folded overflow area can have no screen rectangle. Check the NIM_ADD receipt.
        var s=new StringBuilder(96);GetWindowText(h,s,96);return s.ToString()=="FloatLingo.Tray.Registered";
    }
    public static uint Thread(IntPtr h){int pid;return GetWindowThreadProcessId(h,out pid);}
    public static IntPtr Find(int id,string cls) {
        IntPtr found=IntPtr.Zero;
        EnumWindows((h,p)=>{
            int pid;GetWindowThreadProcessId(h,out pid);
            if(pid!=id) return true;
            var s=new StringBuilder(256);GetClassName(h,s,256);
            if(s.ToString()==cls) {
                if(found!=IntPtr.Zero) { found=(IntPtr)(-1);return false; }
                found=h;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    public static R Rect(IntPtr h){ R r; if(!GetWindowRect(h,out r))throw new Exception("Missing window");return r;}
    public static bool Hidden(IntPtr h){int result;return DwmGetWindowAttribute(h,14,out result,4)==0&&result!=0;}
    public static void Click(IntPtr h,int x,int y,bool right) {
        var d=GetDpiForWindow(h)/96.0;
        IntPtr p=(IntPtr)(((int)(y*d)<<16)+(int)(x*d));
        uint down=(uint)(right?516:513);
        PostMessage(h,512,IntPtr.Zero,p);
        PostMessage(h,down,(IntPtr)(right?2:1),p);
        PostMessage(h,down+1,IntPtr.Zero,p);
    }
    public static string Label(IntPtr h,int i) {
        IntPtr menu;
        SendMessageTimeout(h,0x1E1,IntPtr.Zero,IntPtr.Zero,2,400,out menu);
        var s=new StringBuilder(256);
        GetMenuString(menu,(uint)i,s,256,0x400);return s.ToString();
    }
}
'@
$null=[TrayQA]::SetThreadDpiAwarenessContext([IntPtr](-4))
function Assert-FloatWindow([int]$Width,[int]$Height,[bool]$Hidden=$false) {
    for($i=0;$i -lt 25;$i++){
        $r=[TrayQA]::Rect($main)
        $scale=[TrayQA]::GetDpiForWindow($main)/96
        if([Math]::Abs($r.right-$r.left-$Width*$scale) -lt 2 -and [Math]::Abs($r.bottom-$r.top-$Height*$scale) -lt 2 -and [TrayQA]::Hidden($main) -eq $Hidden){return}
        Start-Sleep -Milliseconds 48
    }
    throw "Expected ${Width}x${Height} hidden=$Hidden. Observed $(($r.right-$r.left)/$scale)x$(($r.bottom-$r.top)/$scale) hidden=$([TrayQA]::Hidden($main))"
}
function Send-FloatClick([int]$X,[int]$Y,[switch]$Right){
    [TrayQA]::Click($main,$X,$Y,$Right.IsPresent)
    Start-Sleep -Milliseconds 190
}
function Invoke-Notification([int]$Action,[string]$Auto='暂停自动划词',[string]$Visibility='隐藏浮译'){
    # NOTIFYICON_VERSION_4, WM_CONTEXTMENU for icon 1, within the test desktop.
    $null=[TrayQA]::PostMessage($tray,32878,[IntPtr]((450 -shl 16)+700),[IntPtr]0x1007B)
    for($j=0;$j -lt 30;$j++){
        Start-Sleep -Milliseconds 41
        $popup=[TrayQA]::Find($app.Id,'#32768')
        if($popup.ToInt64() -gt 0){break}
    }
    if($popup.ToInt64() -le 0 -or [TrayQA]::Thread($popup) -ne [TrayQA]::Thread($tray)){throw 'Missing or duplicate menu on tray thread'}
    Start-Sleep -Milliseconds 150
    $labels=@(0,1,2,4 | ForEach-Object {[TrayQA]::Label($popup,$_)})
    if(($labels -join '|') -ne "设置与快捷键|$Auto|$Visibility|退出浮译"){throw "Unexpected menu $labels"}
    $keys=if(!$Action){@(27)}else{@(40)*$Action+@(13)}
    foreach($k in $keys) {
        $null=[TrayQA]::PostMessage($popup,256,[IntPtr]$k,[IntPtr]1)
        Start-Sleep -Milliseconds 38
    }
    Start-Sleep -Milliseconds 215
    if([TrayQA]::Find($app.Id,'#32768') -ne [IntPtr]::Zero){throw "Menu did not dismiss for action $Action"}
}
$exe=(Resolve-Path -LiteralPath $Binary).Path
$app=Start-Process -FilePath $exe -WindowStyle Hidden -PassThru
try {
    Start-Sleep -Milliseconds 1050
    $main=[TrayQA]::Find($app.Id,'Window Class')
    $tray=[TrayQA]::Find($app.Id,'FloatLingo.Tray')
    if($tray.ToInt64() -le 0 -or $main.ToInt64() -le 0 -or [TrayQA]::Thread($tray) -eq [TrayQA]::Thread($main)){throw 'The tray must have its own window and thread'}
    if(![TrayQA]::Registered($tray)){throw 'Explorer did not register icon 1'}
    Assert-FloatWindow 40 40
    'One registered tray icon. Separate event loops.'
    Invoke-Notification 0
    Send-FloatClick 20 20 -Right
    Assert-FloatWindow 190 176
    Invoke-Notification 1
    Assert-FloatWindow 372 402
    'Tray settings opened from floating menu.'
    # Change a non-secret field and keep it unsaved across repeated tray commands.
    Send-FloatClick 175 62
    Send-FloatClick 330 212
    foreach($i in 1..3) {
        Invoke-Notification 0
        Assert-FloatWindow 372 402
        Invoke-Notification 1
        Assert-FloatWindow 372 402
    }
    Invoke-Notification 2
    Assert-FloatWindow 372 402
    function Read-DisposableSettings {
        $bytes=[IO.File]::ReadAllBytes((Join-Path $env:FLOATLINGO_HOME 'settings.dpapi'))
        [Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect($bytes,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser))|ConvertFrom-Json
    }
    $paused=Read-DisposableSettings
    if($paused.auto -or $paused.gpu){throw 'Tray action committed unrelated draft values.'}
    Send-FloatClick 317 375
    Assert-FloatWindow 40 40
    $saved=Read-DisposableSettings
    if($saved.auto -or !$saved.gpu){throw 'Draft lost while opening tray.'}
    'Repeated dismissals, shared settings and isolated draft save passed.'
    Send-FloatClick 20 20 -Right
    Assert-FloatWindow 190 176
    Send-FloatClick 47 85
    Assert-FloatWindow 40 40
    if(!(Read-DisposableSettings).auto){throw 'Floating menu did not resume auto selection.'}
    Invoke-Notification 3
    Assert-FloatWindow 40 40 $true
    Invoke-Notification 1 '暂停自动划词' '显示浮译'
    Assert-FloatWindow 372 402
    Send-FloatClick 258 375
    Assert-FloatWindow 40 40 $true
    $null=[TrayQA]::PostMessage($tray,32878,0,[IntPtr]0x10400)
    Assert-FloatWindow 40 40
    'Hide, open settings from hidden, cancel, then left-click restore passed.'
    $null=[TrayQA]::PostMessage($tray,[TrayQA]::RegisterWindowMessage('TaskbarCreated'),0,0)
    Start-Sleep -Milliseconds 650
    Invoke-Notification 0
    Send-FloatClick 20 20 -Right
    Assert-FloatWindow 190 176
    Send-FloatClick 55 55
    Assert-FloatWindow 372 402
    Invoke-Notification 0
    Assert-FloatWindow 372 402
    Send-FloatClick 259 375
    Assert-FloatWindow 40 40
    Invoke-Notification 3
    Assert-FloatWindow 40 40 $true
    Invoke-Notification 4 '暂停自动划词' '显示浮译'
    if(!$app.WaitForExit(2200) -or $app.ExitCode -ne 0){throw 'Exit from hidden tray failed.'}
    if([TrayQA]::Find($app.Id,'FloatLingo.Tray') -ne [IntPtr]::Zero){throw 'Tray window leaked.'}
    'Explorer restart message, floating settings, hidden tray exit passed.'
}finally{
    if(!$app.HasExited){
        if($tray.ToInt64() -gt 0){$null=[TrayQA]::PostMessage($tray,31,0,0)}
        if($main.ToInt64() -gt 0){$null=[TrayQA]::PostMessage($main,16,0,0)}
        if(!$app.WaitForExit(1800)){$app.Kill()}
    }
}
