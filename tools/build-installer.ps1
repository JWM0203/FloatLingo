# PowerShell 7. Wrap a verified FloatLingo Windows ZIP without rebuilding the app.
[CmdletBinding()]
param(
    [string]$Archive,
    [string]$OutputDirectory,
    [string]$MakeNSIS,
    [ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSha256
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw -Encoding utf8
if ($manifest -notmatch '(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"') { throw 'Expected a numeric release version.' }
$version = $Matches[1]
$prefix = "FloatLingo-$version-windows-x64"
if (!$Archive) { $Archive = Join-Path $root "dist/$prefix.zip" }
if (!$OutputDirectory) { $OutputDirectory = Join-Path $root "dist/windows-$version" }
if (!$MakeNSIS) { $MakeNSIS = (Get-Command makensis.exe -ErrorAction Stop).Source }
$MakeNSIS = (Resolve-Path -LiteralPath $MakeNSIS).Path
$zip = (Resolve-Path -LiteralPath $Archive).Path
$zipHash = (Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()
if ($ExpectedSha256 -and $zipHash -ne $ExpectedSha256) { throw 'Portable package checksum mismatch.' }

# Only extract the five known files into an independent, empty staging directory.
$stage = Join-Path ([IO.Path]::GetTempPath()) ('FloatLingo-stage-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path (Join-Path $stage 'tools')
$files = @('FloatLingo.exe', 'LICENSE', 'START_HERE.txt', 'THIRD-PARTY-NOTICES.txt', 'tools/install_offline.py')
$package = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $entries = @($package.Entries | Where-Object { $_.Name })
    $names = @($entries | ForEach-Object { $_.FullName.Replace('\', '/') })
    $expected = @($files | ForEach-Object { "FloatLingo/$_" })
    if (Compare-Object $names $expected -CaseSensitive) { throw 'Unexpected portable package contents.' }
    foreach ($file in $files) {
        $entry = $entries[$names.IndexOf("FloatLingo/$file")]
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $stage $file))
    }
} finally { $package.Dispose() }
$header = Get-Content -LiteralPath (Join-Path $stage 'START_HERE.txt') -TotalCount 1 -Encoding utf8
if (!$header.EndsWith("FloatLingo $version")) { throw 'Archive version does not match Cargo.toml.' }

$setup = Join-Path $stage "$prefix-setup.exe"
& $MakeNSIS '/V2' '/INPUTCHARSET' 'UTF8' "/DSTAGE=$stage" "/DOUTFILE=$setup" "/DVERSION=$version" (Join-Path $PSScriptRoot 'installer.nsi')
if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw 'NSIS build failed.' }
if ((Get-Item -LiteralPath $setup).VersionInfo.ProductVersion -ne $version) { throw 'Incorrect installer version.' }

$out = (New-Item -Path $OutputDirectory -ItemType Directory -Force).FullName
$zipOut = Join-Path $out "$prefix.zip"
$exeOut = Join-Path $out "$prefix-setup.exe"
if ($zip -ne $zipOut) { Copy-Item -LiteralPath $zip -Destination $zipOut }
Copy-Item -LiteralPath $setup -Destination $exeOut
if ((Get-FileHash -LiteralPath $zipOut).Hash -ne $zipHash) { throw 'Portable package changed during the build.' }
$hashes = foreach ($file in $zipOut, $exeOut) {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $file).Hash.ToLowerInvariant(), [IO.Path]::GetFileName($file)
}
$hashes | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
$hashes
Write-Output "Output directory $out"
