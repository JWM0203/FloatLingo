# PowerShell 7 x64. Run the published installer in its isolated test mode.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$PackageDirectory, [switch]$TestWindow)
$ErrorActionPreference = 'Stop'
$package = (Resolve-Path -LiteralPath $PackageDirectory).Path
$installers = @(Get-ChildItem -LiteralPath $package -Filter '*-setup.exe' -File)
$archives = @(Get-ChildItem -LiteralPath $package -Filter '*.zip' -File)
if ($installers.Count -ne 1 -or $archives.Count -ne 1) { throw 'Expected one installer and one portable ZIP.' }
$setup = $installers[0]
$archive = $archives[0]
$sums = Get-Content -LiteralPath (Join-Path $package 'SHA256SUMS.txt') -Encoding utf8
foreach ($file in $archive, $setup) {
    if ($sums -notcontains ((Get-FileHash -LiteralPath $file.FullName).Hash + '  ' + $file.Name)) {
        throw "Checksum mismatch for $($file.Name)"
    }
}
$testKey = 'HKCU:\Software\FloatLingo.InstallerTest'
if (Test-Path -LiteralPath $testKey) { throw 'A previous test registration exists. Inspect it before testing again.' }
$workspace = Join-Path ([IO.Path]::GetTempPath()) ('floatlingo-qa-' + [guid]::NewGuid())
$null = New-Item -Path $workspace -ItemType Directory
$workspace = (Resolve-Path -LiteralPath $workspace).Path
$folder = Join-Path $workspace 'FloatLingo 安装测试'
$app = Join-Path $folder 'app'
$binary = Join-Path $app 'FloatLingo.exe'
$remove = Join-Path $app 'Uninstall.exe'
$source = Join-Path $workspace 'portable'
$note = Join-Path $app 'user-file.txt'
[IO.Compression.ZipFile]::ExtractToDirectory($archive.FullName, $source)
$payload = Join-Path $source 'FloatLingo'
$expected = @(Get-ChildItem -LiteralPath $payload -Recurse -File)
if ($expected.Count -ne 5) { throw 'Unexpected file count in ZIP.' }
$shell = New-Object -ComObject WScript.Shell
function Invoke-PackageTest([string]$Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/S /SMOKE' -WindowStyle Hidden -PassThru
    if (!$process.WaitForExit(30000) -or $process.ExitCode) { throw "Test process failed ($($process.ExitCode)) for $Path" }
}
$previousTemp, $previousTmp, $previousHome = $env:TEMP, $env:TMP, $env:FLOATLINGO_HOME
try {
    $env:TEMP = $env:TMP = $workspace
    Write-Output "Isolated test directory $workspace"
    foreach ($pass in 1, 2) {
        Invoke-PackageTest $setup.FullName
        foreach ($item in $expected) {
            $name = [IO.Path]::GetRelativePath($payload, $item.FullName)
            if ((Get-FileHash -LiteralPath $item.FullName).Hash -ne (Get-FileHash -LiteralPath (Join-Path $app $name)).Hash) {
                throw "Installed file mismatch $name"
            }
        }
        $record = Get-ItemProperty -LiteralPath $testKey
        if ($record.InstallLocation -ne $app -or $record.DisplayVersion -ne $setup.VersionInfo.ProductVersion -or
            $record.UninstallString -ne ('"' + $remove + '"') -or !(Test-Path -LiteralPath $remove)) { throw 'Invalid uninstall record.' }
        foreach ($link in 'Start.lnk','Desktop.lnk') {
            $path = Join-Path $folder $link
            if (!(Test-Path -LiteralPath $path) -or $shell.CreateShortcut($path).TargetPath -ne $binary) { throw "Invalid $link" }
        }
        if ($pass -eq 1) {
            Set-Content -LiteralPath $note -Value 'keep' -NoNewline -Encoding utf8
            Set-Content -LiteralPath (Join-Path $app 'START_HERE.txt') -Value 'old guide' -Encoding utf8
        }
        Write-Output "Pass $pass verified five payloads, two links and the uninstall record."
    }
    if ($TestWindow) { & (Join-Path $PSScriptRoot 'smoke.ps1') -Binary $binary }
} finally {
    try {
        if ((Test-Path -LiteralPath $remove) -and (Test-Path -LiteralPath $testKey)) {
            Invoke-PackageTest $remove
            for ($i=0; $i -lt 100 -and (Test-Path -LiteralPath $remove); $i++) { Start-Sleep -Milliseconds 100 }
        }
    } finally { $env:TEMP, $env:TMP, $env:FLOATLINGO_HOME = $previousTemp, $previousTmp, $previousHome }
}
if ((Test-Path -LiteralPath $testKey) -or (Get-Content -LiteralPath $note -Raw) -ne 'keep' -or
    @(Get-ChildItem -LiteralPath $folder -Recurse -Force -File).Count -ne 1) { throw 'Incomplete uninstall or lost user data.' }
Write-Output 'Uninstall removed the test shortcuts, package files and registry entry. User file preserved.'
