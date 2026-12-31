<div align="center">

# FloatLingo · 浮译

**A tiny Windows translator that opens right beside your selection.**

[![Windows x64](https://img.shields.io/badge/Windows-x64-17685a?style=flat-square)](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)
[![Rust](https://img.shields.io/badge/Rust-native-222d2a?style=flat-square&logo=rust)](Cargo.toml)
[![Latest release](https://img.shields.io/github/v/release/JWM0203/FloatLingo?style=flat-square&color=167d66)](https://github.com/JWM0203/FloatLingo/releases/latest)
[![GitHub stars](https://img.shields.io/github/stars/JWM0203/FloatLingo?style=flat-square&logo=github&color=297c71)](https://github.com/JWM0203/FloatLingo/stargazers)
[![MIT](https://img.shields.io/badge/license-MIT-25815f?style=flat-square)](LICENSE)
<a href="https://gitee.com/jwm0302/FloatLingo"><img src="https://img.shields.io/badge/Gitee-China%20mirror-C71D23?style=flat-square&logo=gitee" alt="Gitee mirror"></a>

[![小红书开源推文](https://img.shields.io/badge/%E5%B0%8F%E7%BA%A2%E4%B9%A6-%E5%BC%80%E6%BA%90%E6%8E%A8%E6%96%87-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white)](https://xhslink.com/o/4nt9lFUdFdF)
[![小红书视频效果](https://img.shields.io/badge/%E5%B0%8F%E7%BA%A2%E4%B9%A6-%E8%A7%86%E9%A2%91%E6%95%88%E6%9E%9C-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white)](https://xhslink.com/o/6N3rqbA0Id1)

[简体中文](README.zh-CN.md) · **[Windows installer (EXE)](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)** · [Portable ZIP](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64.zip) · [Release notes](https://github.com/JWM0203/FloatLingo/releases/tag/v0.1.3) · [SHA-256](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/SHA256SUMS.txt) · [Test report](docs/TESTING.md)

[![Watch FloatLingo in action, 24 seconds](docs/media/cover-en.png)](docs/media/FloatLingo-0.1.0-en.mp4)

[English demo · MP4](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.0/FloatLingo-0.1.0-en.mp4) · [中文演示 · MP4](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.0/FloatLingo-0.1.0-zh-CN.mp4) · [Actual window](docs/media/expanded.png)

</div>
## Your first translation

**[Download the Windows x64 installer](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)** (1.34 MiB). Run it to install for your account without administrator privileges. Setup creates a Start menu shortcut and a desktop shortcut by default. Uncheck **创建桌面快捷方式** to skip the desktop shortcut.

For a portable copy, [download the ZIP](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64.zip) (1.68 MiB), extract it and run **FloatLingo.exe**. Both builds share the same settings. Right-click the floating button or tray icon and choose **退出浮译** before upgrading or switching builds.

A 40-pixel floating button appears on the right. Drag it anywhere. **Right-click the tray icon** near the clock for settings, pause or resume, hide or show, and quit. Left-click the icon to restore the hidden button. If the icon is missing, check the up arrow near the clock.

The desktop app is native Rust, with a Simplified Chinese interface. Use Windows 11 with Chinese display fonts installed.

Try selecting this line in a browser or document reader.

> A good translation preserves the tone and meaning of the original text.

| Select | Translate | Explain |
| --- | --- | --- |
| <img src="docs/media/selection.png" width="210" alt="Selection toolbar"> | <img src="docs/media/translation.png" width="340" alt="Translation card"> | <img src="docs/media/explain.png" width="340" alt="DeepSeek explanation"> |

Select a phrase to bring up the toolbar above it. To skip a phrase, just select another one. The toolbar follows the latest selection and leaves the next line free when there is space above. Your selection stays on your PC until you choose an action. Click **翻译** for a translation or **解释** for an explanation in Chinese. The original application keeps focus. Click elsewhere to dismiss the card.

- Click the gray source line to expand it. Use the pin to keep the card visible, the arrows to change the target language, and **复制译文** to copy.
- Click the engine name to retranslate this passage once. Your usual engine stays selected for the next passage. Switching back to a result reuses it until you close the card.
- Click the floating button for manual input, screenshot OCR or captions. The floating button and the tray icon share a single settings panel. Reopening it keeps your current tab and unsaved edits.

Both downloads are unsigned. Compare `Get-FileHash` against the [published checksums](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/SHA256SUMS.txt) or build from source. The 0.1.0 clips show actual app windows composited over sample pages. Since 0.1.1 the selection toolbar normally opens above the line. The caption demo uses synthesized speech.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + Alt + T` | Translate the focused selection. If unavailable, show the compatibility toolbar or the editor. |
| `Ctrl + Alt + Q` | Select a screen region. Review or correct the recognized text before translating. |
| `Ctrl + Alt + L` | Show the caption consent card or stop an active session. |
| `Ctrl + Alt + H` | Hide or restore the floating button. |
| `Ctrl + Enter` | Translate from the editor. |
| `Esc` | Dismiss, cancel a capture or stop captions. |

FloatLingo uses left-button presses and releases to detect a drag or double-click, then reads the selection through Windows UI Automation. It does not save a mouse or selection history. Compatibility depends on the host exposing a text selection. Scans, custom controls and elevated windows may not do so. Try pasting text manually or use OCR where screen capture is allowed. Add process names to the exclusion list under **划词与截图**. Shortcut conflicts appear at the bottom of settings.

## WPS Writer and custom text controls

Select text in a WPS Writer paragraph or table cell to show the regular toolbar. If Windows UI Automation cannot read the selection, FloatLingo tries the active Writer document directly when compatibility is enabled. Neither a drag nor `Ctrl + Alt + T` requests a temporary copy. For unavailable selections, MeetingCopilot, WPS and some custom views with a text cursor can show a separate toolbar.

- **框选识别** runs local OCR without touching the clipboard. When capture protection is detected or cannot be checked for MeetingCopilot, the toolbar offers manual entry instead. The preview and translation windows do not inherit another app's capture protection.
- **复制取词** retries the original WPS Writer pane if available. Only this button can send `Ctrl + C` if needed. FloatLingo tries to restore the original clipboard. It cancels if it cannot prepare a backup. History or sync tools may still retain the temporary copy. Use OCR or manual entry when your clipboard matters.

Both paths show a local preview. Choose Translate or Explain to submit the text. Turn off **兼容取词** under **划词与截图** to disable this extra toolbar.

## Choose a translator

Right-click the button and choose **设置与快捷键**. The first tab sets the default translator. No API credentials are bundled. Online providers may charge for use.

| Engine | Setup and behavior |
| --- | --- |
| Google public endpoint | Initial default for short passages. Keyless, unofficial and subject to throttling or changes. Text is sent in the HTTPS request URL. Limit of 2,200 UTF-8 bytes. |
| [Youdao](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/) | Enter an application ID and secret for the signed V3 text translation request. |
| [Google Cloud](https://docs.cloud.google.com/translate/docs/reference/rest/v2/translate) | Supply an API key for Cloud Translation Basic v2. |
| [DeepSeek Flash](https://api-docs.deepseek.com/api/create-chat-completion/) | Add a DeepSeek key for explanations. To use `deepseek-flash` for translation too, choose it for one card or make it the default. |
| Local · 本机离线 | Install the optional English and Chinese models. CPU inference, no cloud fallback, cloud explanations disabled. |

FloatLingo guesses a Chinese or English target from the mix of characters. You can flip it on the card. The app accepts up to 6,000 characters per request. Each service may impose further limits.

## Screenshots, captions and offline translation

| Review recognized text | Translate locally | Follow playback |
| --- | --- | --- |
| <img src="docs/media/ocr.png" width="320" alt="Editable OCR preview"> | <img src="docs/media/offline.png" width="320" alt="Offline result"> | <img src="docs/media/captions.png" width="365" alt="Bilingual captions"> |

**Screenshot OCR.** Windows OCR uses installed recognition language packs. The optional NVIDIA path runs [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) in a separate Conda environment. Both paths keep the image local. See [model setup](docs/MODELS.md).

**Captions.** Enter an [Alibaba Cloud DashScope](https://help.aliyun.com/zh/model-studio/fun-asr-client-events) key under **语音字幕**. After you press **开始字幕**, all audio on the default playback device, including sounds from other applications, goes to cloud speech recognition. The microphone stays off. The selected translator receives finalized sentences. Speech recognition still uses the network with local text translation selected. Ask participants for permission before starting.

**Offline translation.** Install 64-bit Python and run the following command from `%LOCALAPPDATA%\Programs\FloatLingo` or the extracted portable application folder. Choose **本机离线** after installation. The optional script downloads two [Argos packages](https://github.com/argosopentech/argospm-index), checks their SHA-256 hashes and installs a dedicated CTranslate2 environment. The runtime and models used about 291 MiB on the test machine.

```powershell
py -3.13 tools/install_offline.py
```

Python is only needed for optional local models. GPU OCR and offline translation start separately on demand. Each worker exits after roughly five idle minutes.

## Size and privacy

The 0.1.3 Windows binary measures **3.91 MiB**. After repeated selections in Chrome and a WPF text box, version 0.1.1 used a **working set of about 19 MiB** on one Windows 11 machine. This excludes optional workers. See the [test report](docs/TESTING.md) for measurements, scope and limitations.

Settings live in `%APPDATA%\FloatLingo\settings.dpapi`, protected by Windows DPAPI for the current user. FloatLingo does not keep a disk history of translations, screenshots or audio. Online services may retain data under their own terms. Use local translation for sensitive text. The automatic toolbar does not simulate Copy or replace your clipboard.

Quit FloatLingo, then uninstall the installed version through Windows Settings → Apps → Installed apps, or delete the portable folder. Both methods keep your profile. Removing the separate FloatLingo user directory also removes local settings and offline models. External Conda environments are managed separately.

## Build and test

Use Rust MSVC x64, Visual Studio C++ Build Tools and a Windows SDK. Ordinary tests require no provider credentials.

```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\FloatLingo.exe
```

See [Windows installer builds and tests](docs/TESTING.md#windows-installer) to package the verified ZIP. See [reproducible device checks](docs/TESTING.md) before opting into any network tests. The repository includes no user settings or weights.

## License

[MIT](LICENSE) for FloatLingo. Dependencies and separately downloaded models retain their own terms. Both packages include third-party notices. Built with lessons from [MeetingCopilot](https://github.com/JWM0203/MeetingCopilot) and the work of [egui](https://github.com/emilk/egui), [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) and [Argos Translate](https://github.com/argosopentech/argos-translate).
<a 
