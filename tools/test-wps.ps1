# Requires WPS Writer and the test executable built by cargo test --no-run.
# Never activate a window, send input, or use an existing Writer session.
param([Parameter(Mandatory)][string]$TestBinary)

$ErrorActionPreference = 'Stop'
$TestBinary = (Resolve-Path -LiteralPath $TestBinary).Path
if (-not ('WriterFixture' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WriterFixture {
    [DllImport("oleaut32.dll")] static extern int GetActiveObject(
        ref Guid clsid, IntPtr reserved, [MarshalAs(UnmanagedType.IUnknown)] out object app);
    [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, int kind);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr h, IntPtr after, string cls, IntPtr title);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    public static bool Running(Guid clsid) {
        object app;
        return GetActiveObject(ref clsid, IntPtr.Zero, out app) == 0;
    }
}
'@
}
function Get-WriterView([IntPtr]$Pane) {
    $view = [WriterFixture]::FindWindowEx($Pane, 0, '_WwG', 0)
    if ($view -eq [IntPtr]::Zero) { throw 'Missing WPS document view' }
    return $view
}
function Test-WriterCase([string]$Case, [IntPtr]$Other = 0) {
    $env:FLOATLINGO_WRITER_TEST = "$root,$view,$Other"
    $env:FLOATLINGO_WRITER_CASE = $Case
    # The test executable uses the Windows GUI subsystem. Explicitly wait for
    # it and capture stdout even when PowerShell would launch it asynchronously.
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $TestBinary
    $start.Arguments = 'selection::compat::writer::tests::writer_fixture --ignored --exact --nocapture --test-threads=1'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $proc = [Diagnostics.Process]::Start($start)
    try {
        $read = $proc.StandardOutput.ReadToEndAsync()
        if (!$proc.WaitForExit(10000)) { $proc.Kill(); throw "WPS fixture timeout for $Case" }
        $result = $read.GetAwaiter().GetResult()
        $exitCode = $proc.ExitCode
    } finally {
        $proc.Dispose()
    }
    if ($exitCode -ne 0 -or $result -notmatch 'test result: ok\. 1 passed') {
        throw "WPS fixture failed for $Case. $result"
    }
    Write-Output "PASS $Case"
}
$prog = [type]::GetTypeFromProgID('KWPS.Application', $true)
if ([WriterFixture]::Running($prog.GUID)) { throw 'Skipping an existing WPS Writer session' }
$fg = [WriterFixture]::GetForegroundWindow()
$seq = [WriterFixture]::GetClipboardSequenceNumber()
$oldTest = $env:FLOATLINGO_WRITER_TEST
$oldCase = $env:FLOATLINGO_WRITER_CASE
$app = New-Object -ComObject KWPS.Application
if ($app.Visible -or $app.Documents.Count -gt 0) { throw 'Unexpected live WPS instance' }
$first = $second = $null
try {
    $first = $app.Documents.Add()
    $sample = 'before | FloatLingo test 云计算 | 第二次划词 | after'
    $first.Content.Text = $sample
    $first.Range(9, 28).Select()
    $pane = $app.ActiveWindow.Hwnd
    $root = [WriterFixture]::GetAncestor($pane, 2)
    $view = Get-WriterView $pane
    Test-WriterCase 'selected'
    $index = $sample.IndexOf('第二次划词')
    $first.Range($index, ($index + 5)).Select()
    Test-WriterCase 'changed'
    $first.Range(0, 0).Select()
    Test-WriterCase 'caret'
    $first.Range(9, 28).Select()
    $second = $app.Documents.Add()
    $second.Content.Text = 'Other document | second tab'
    $second.Range(0, 14).Select()
    Test-WriterCase 'other' (Get-WriterView $app.ActiveWindow.Hwnd)
} finally {
    $env:FLOATLINGO_WRITER_TEST = $oldTest
    $env:FLOATLINGO_WRITER_CASE = $oldCase
    if ($null -ne $second) { $second.Close(0) }
    if ($null -ne $first) { $first.Close(0) }
    if ($app.Documents.Count -eq 0 -and !$app.Visible) { $app.Quit(0) }
    Write-Output "Focus unchanged = $($fg -eq [WriterFixture]::GetForegroundWindow())"
    Write-Output "Clipboard sequence unchanged = $($seq -eq [WriterFixture]::GetClipboardSequenceNumber())"
}
