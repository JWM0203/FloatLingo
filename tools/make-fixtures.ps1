# Windows PowerShell with the English US speech and font components.
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference="Stop"
if ($PSVersionTable.PSEdition -ne 'Desktop') {
    & powershell.exe -NoProfile -File $PSCommandPath -Directory $Directory
    exit $LASTEXITCODE
}
Add-Type -AssemblyName System.Drawing,System.Speech
$dir=New-Item -ItemType Directory -Path $Directory -Force
$phrase="The next train to London leaves at nine."
$png=Join-Path $dir.FullName "sample.png"
$pcm=Join-Path $dir.FullName "sample.pcm"
if((Test-Path -LiteralPath $png) -or (Test-Path -LiteralPath $pcm)){throw "Choose an empty output folder"}
$im=[Drawing.Bitmap]::new(790,102)
$g=[Drawing.Graphics]::FromImage($im)
$font=[Drawing.Font]::new('Segoe UI',25)
try{
    $g.Clear([Drawing.Color]::White)
    $g.TextRenderingHint=[Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $g.DrawString($phrase,$font,[Drawing.Brushes]::Black,22,24)
    $im.Save($png,[Drawing.Imaging.ImageFormat]::Png)
}finally{
    $font.Dispose()
    $g.Dispose()
    $im.Dispose()
}
$speaker=[System.Speech.Synthesis.SpeechSynthesizer]::new()
$stream=[IO.File]::Open($pcm,[IO.FileMode]::CreateNew)
try{
    $format=[System.Speech.AudioFormat.SpeechAudioFormatInfo]::new(16000,[System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen,[System.Speech.AudioFormat.AudioChannel]::Mono)
    $speaker.SelectVoice('Microsoft Zira Desktop')
    $speaker.SetOutputToAudioStream($stream,$format)
    $speaker.Rate=-1
    $speaker.Speak($phrase)
    $speaker.SetOutputToNull()
    $stream.Write([byte[]]::new(32000),0,32000)
}finally{
    $stream.Dispose()
    $speaker.Dispose()
}
"Created sample.png and sample.pcm in $Directory"
