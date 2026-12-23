# FloatLingo 0.1.0 test report

## Scope

Windows 11 x64 build 22631, 125% display scaling, Rust 1.95.0 MSVC and an NVIDIA GeForce RTX 5070 Ti Laptop GPU. Figures below are snapshots from one machine.

| Check | Observed result |
| --- | --- |
| Locked release build | Windows x64 executable, 4,036,096 bytes (3.85 MiB). No model weights or GPU renderer. |
| Idle button | Approximately 13.3 MiB working set, 3.7 MiB private allocation. Sampled before using any engine or model. |
| Geometry | 40 × 40 logical button, 202 × 38 toolbar, 356 × 168 short result. At 125%, 50 × 50, 253 × 48 and 445 × 210 physical pixels. |
| Unit and UI state tests | 18 passed. Includes request cancellation, stale messages, clipboard-free selection state, local-only safeguards, response parsers, protection round trip, raster seams and audio conversion. |
| Explicit integration tests | Six test functions passed. The provider loop skipped unconfigured Youdao and Google Cloud requests. |
| Separate WPF text window | Dragged across a full sentence. Only the toolbar appeared. Clicked Translate, saw the offline translation, opened and closed the engine picker. The source retained focus. |
| Region picker | Selected a region over the same blue-highlighted WPF sentence. Windows OCR and PaddleOCR both returned the full input in a review window. A separate click produced an offline translation. |
| OCR timing | One 790 × 102 test image on PaddleOCR took 4.32 s for the initial worker and 19.4 ms on the next request. Excludes picking and translation. |
| Translation | Google public endpoint returned Chinese, DeepSeek Flash translated directly and streamed an explanation. Argos models produced Chinese and English locally. Youdao and Google Cloud response shapes were tested locally only. |
| Speech | Opened the default WASAPI playback endpoint locally. Separately, a synthesized English PCM file went through the real DashScope socket and Google translation. No personal desktop audio was sent in tests. |
| Manual UI paths | The packaged app exposed input, blocked blank submissions, prompted before captions, opened settings without credentials, saved DPAPI settings, paused selection and exited. |

The speech test recognized “The next train to London leaves at nine.” and returned “下一班去伦敦的火车九点出发。” This does not cover a sustained live call, alternate playback drivers, every text provider, mixed-DPI monitor changes or other Windows versions. No live Youdao or Google Cloud request was verified. The public Google endpoint can change without notice.

## Repeat the checks

Use PowerShell 7, a Rust MSVC toolchain and the Windows SDK. Run from the repository root. Close the interactive copy before the smoke test. It uses a fresh temporary settings directory.

```powershell
cargo test --locked --release
cargo clippy --locked --release --all-targets --all-features -- -D warnings
cargo build --locked --release
pwsh -NoProfile -File tools/smoke.ps1 -Binary .\target\release\FloatLingo.exe
```

For the six opt-in integration tests, configure the services in the app, install the optional [local models](MODELS.md), and install the Microsoft Zira Desktop English voice. Generate a synthetic image and speech file in a fresh directory. The following command makes real network requests and can incur charges. Supply synthetic fixtures only.

```powershell
$fixtures = Join-Path $env:TEMP ([guid]::NewGuid().ToString('N'))
pwsh -NoProfile -File tools/make-fixtures.ps1 -Directory $fixtures
$env:FL_FIXTURE_IMAGE = Join-Path $fixtures 'sample.png'
$env:FL_FIXTURE_PCM = Join-Path $fixtures 'sample.pcm'
cargo test --locked --release -- --ignored --nocapture --test-threads=1
```

The optional development renderer runs the normal translator, OCR worker and speech socket on the samples. It also makes network requests. It saves the app's own pixels, substitutes a blank settings draft and skips the global selection listener. The feature is excluded from production builds. The demonstration clips place those windows over illustrated pages and use a synthetic voice. Timing is edited.

```powershell
$env:FL_CAPTURE_DIR = Join-Path $fixtures 'windows'
cargo run --locked --release --features showcase -- --showcase
```

## Manual regression checklist

1. In a supported editor select a sentence with a drag, then click away. Confirm the original clipboard contents and input focus remain intact.
2. Select again, translate, pin, and click the document. Unpin and use Escape. Confirm late network replies never reopen the panel.
3. Change the default translator to offline. Repeat with the network unavailable and confirm the explanation action is disabled.
4. Press Ctrl+Alt+Q, cancel, and then repeat with an image. Check the editable review step before submitting.
5. Use the caption confirmation card only with consent. Stop via the button or Ctrl+Alt+L and verify capture ends.
