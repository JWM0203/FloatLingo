# FloatLingo test reports

## 0.1.3 selection compatibility

All 36 default tests passed. Clippy passed with warnings denied. The isolated clipboard test, Writer native document fixture and covered selection test were run separately. The release binary is 4,098,560 bytes.

### WPS Writer mouse tests

Two Windows desktop runs used temporary WPS Writer documents with six paragraphs and six table rows at 110% document zoom and 125% display scaling. Each run used real pointer movements and left-button events to select English and Chinese text, alternating direction without dismissing the previous toolbar. Screenshots confirmed the regular Translate, Explain and Copy controls. The test measured time from button release to the toolbar appearing at the new position.

| Text location | Regular toolbar visible | Median | Range |
| --- | ---: | ---: | ---: |
| Paragraphs | 12/12 | 29 ms | 27–123 ms |
| Table cells | 12/12 | 33 ms | 28–57 ms |

In the second run, all 12 toolbars remained visible after one second. WPS retained focus and the clipboard sequence stayed unchanged. Three table drags ended one character short of the intended range in Writer. Each still produced a toolbar for the actual selection. These checks cover toolbar visibility on this machine. They did not submit text to a translation service.

### Automated and opt-in checks

The headless egui test uses a selectable label like the native MeetingCopilot answer view. Releasing a drag produces no copy. A subsequent Copy event returns only the highlighted substring. The UI state tests cover stale messages, local review and existing profiles. These checks do not exercise a real MeetingCopilot window or a live WPS PDF.

The Windows clipboard test starts a child on a new noninteractive window station, verifies its identity, and uses synthetic text, HTML and bitmap data. It covers restoration, ownerless copies, unrelated owners and timeouts. A simulated publisher offers HTML first, waits 680 ms, then adds Unicode text. The reader must obtain the final text and restore the original HTML and text. It does not send keyboard or mouse input.

```powershell
cargo test --release --locked selection::compat::clipboard::isolated::clipboard_round_trip -- --ignored --exact --nocapture
```

The WPS Writer fixture uses two new, unsaved documents in a hidden WPS instance. With WPS Office 12.1.0.30321, the Rust reader returned the selected bilingual passage and the next selection, rejected an empty caret and ignored the old selection when the second tab became active. Focus and the clipboard sequence stayed unchanged. The fixture checks the native document interface and pane matching. It does not automate a foreground drag, button click or translation request. Close Writer before running it.

```powershell
$built = cargo test --release --locked --no-run --message-format=json | ForEach-Object { $_ | ConvertFrom-Json }
$exe = $built | Where-Object { $_.profile.test -and $_.target.name -eq 'FloatLingo' -and $_.executable } | Select-Object -Last 1 -ExpandProperty executable
./tools/test-wps.ps1 -TestBinary $exe
```

The opt-in foreground test replays mouse-down and mouse-up **inside the gesture handler** against an existing WPS Writer selection. It places a small non-activating test window across both endpoints after the press. On the test machine, the original release-time window lookup rejected the covered table selection. The updated worker delivered the normal toolbar signal in 44 ms. This exercise did not inject mouse input or send a translation request. It does not establish which overlay, if any, was present in an earlier missed gesture.

To repeat it, prepare a non-sensitive, single-line Writer selection. Set `FLOATLINGO_TEST_DRAG` to the decimal editing view HWND followed by the two physical points inside the selection, in the form `HWND,x1,y,x2,y`. Use a 4–500 pixel span from left to right. Run the release test executable with `selection::gestures::writer_test::covered_selection --ignored --exact --nocapture` while Writer has focus. The test checks that both points belong to that view. It never activates or edits the document.

For a full manual check, drag on text in a WPS Writer table. Verify that the standard toolbar opens, that dismissing it leaves the clipboard untouched, and that a subsequent drag uses the latest text. In the fallback toolbar, only the dedicated copy button can issue a single Copy. The WPS polling deadline is 1.5 seconds. Other hosts retain 550 ms.

To check a target app interactively, use a non-sensitive example. Select part of a native answer or a text-based PDF. Dismiss the bar without choosing an action. Check that the clipboard is untouched. Press Ctrl+Alt+T on a custom surface with no standard selection. The shortcut itself must leave the clipboard alone. Choose 复制取词 to preview the substring, then compare the original clipboard formats. Check that 框选识别 launches the local picker without using Copy and that a protected meeting offers manual entry. Repeat with compatibility off and with the application excluded.

## 0.1.2 tray and settings

Windows 11 x64 at 125% scaling. The release executable was 4,058,112 bytes. All 27 default tests passed. Clippy passed with warnings denied. The six optional integrations were skipped.

With other FloatLingo instances closed, run `./tools/test-tray.ps1 -Binary .\target\release\FloatLingo.exe` from an interactive PowerShell 7 session. The test uses a disposable profile and posts notification callbacks to the running app. Its native menus briefly take focus. It does not click the Explorer icon or restart Explorer.

- Verified a registered tray icon on a separate thread. Opening tray settings dismissed the floating menu.
- Reopened the same settings panel three times with an unsaved change. Pausing selection from the tray saved only the pause state. Saving the panel then committed the pending change. The floating menu resumed selection.
- Confirmed hidden settings returned to the hidden state on cancel, left-click restored the button, and the tray menu still worked after a simulated `TaskbarCreated` broadcast. Exit from the tray closed the hidden app and its tray window.

## 0.1.1 selection regression tests

Windows 11 x64, 125% scaling. The release build was 4,034,048 bytes. All 24 default tests passed and Clippy passed with warnings denied. The six optional integrations from 0.1.0 were outside this test run. The interactive tests used a local synthetic page in a fresh Chrome profile and a separate WPF text box. No translation or explanation button was pressed.

| Interaction | Observed behavior in the running build |
| --- | --- |
| Drag across different words in a WPF text box | 10 of 10 toolbars appeared 25–33 ms after release. |
| Move the pointer away immediately after releasing the button in Chrome | 12 of 12 toolbars stayed at the release point. The first appeared after 64 ms and subsequent ones after 25–31 ms. |
| Select short words at the same horizontal position on successive lines | 8 of 8 selections succeeded. The old below-selection position had intercepted the start of the second drag. |
| Expose the WPF selection only after a 127 ms timer fires | 8 of 8 toolbars appeared after 208–212 ms. |
| Start another drag before the delayed selection becomes available | Four groups of five drags produced exactly four toolbars, each at the final release point. |
| Cancel a delayed selection by clicking outside the toolbar | No late toolbar in three trials. |
| Alternate double-clicks and triple-clicks in Chrome | All five nonblank selections showed the bar. The whitespace-only selection did not. |

The test checked the foreground window and clipboard sequence number. Both stayed unchanged during selection. Timings measure from the injected button release until the app window reached toolbar size, sampled every 4 ms. With the toolbar dismissed after the selection checks, the same process had an 18.7 MiB working set and 5.1 MiB in private bytes. These measurements on one machine do not cover every UI Automation provider or a long-running memory test.

## Windows installer

The Windows x64 installer wraps the five portable files unchanged, including the offline installer script and third-party notices. Setup creates a Start menu shortcut. The desktop shortcut is selected by default. The original 0.1.1 ZIP and application tag are unchanged.

On Windows 11, the 1,409,812-byte 0.1.3 installer passed two consecutive installations and an uninstall using the isolated test mode. The test compared all five files with the ZIP, replaced an older copy of the guide, verified both shortcuts and the uninstall record, and checked that an unrelated file survived removal. This run used temporary locations for the shortcuts and a separate test registry key. It did not overwrite a live installation or open a second interactive copy.

To reproduce, place the official portable ZIP in `dist`, use PowerShell 7 with NSIS 3 on PATH, and run the commands below. Alternatively, supply `-MakeNSIS` with the full path to `makensis.exe`. The installer checksum can vary with build time and compiler.

```powershell
./tools/build-installer.ps1 -ExpectedSha256 0f716bb6e20c43b351df3f0da21e2df005d30b10c062b2a468b2744796dd0378
./tools/test-installer.ps1 -PackageDirectory ./dist/windows-0.1.3
```

The test uses `/S /SMOKE` with a unique temp directory and `HKCU\Software\FloatLingo.InstallerTest`. Run only one packaging test at a time. Add `-TestWindow` after closing other FloatLingo instances to run the UI checks with a disposable profile.

## 0.1.0 scope and results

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

For the six opt-in device and provider tests, configure the services in the app, install the optional [local models](MODELS.md), and install the Microsoft Zira Desktop English voice. Generate a synthetic image and speech file in a fresh directory. The following command makes real network requests and can incur charges. Supply synthetic fixtures only.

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
6. Without choosing any toolbar action, select several words on consecutive lines. Move the pointer away immediately after every release. Check that the bar stays near the release point, leaves the next line available and follows the most recent selection. Repeat at the top of a monitor.
7. On a slow document, drag several times before releasing on the last word. Dismiss it by clicking elsewhere. No superseded result should appear. Repeat using Escape to cancel.
