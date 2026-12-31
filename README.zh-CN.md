<div align="center">

# 浮译 · FloatLingo

**划词后点一下，译文就在原文旁边。**

[![Windows x64](https://img.shields.io/badge/Windows-x64-17685a?style=flat-square)](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)
[![Rust](https://img.shields.io/badge/Rust-native-222d2a?style=flat-square&logo=rust)](Cargo.toml)
[![Latest release](https://img.shields.io/github/v/release/JWM0203/FloatLingo?style=flat-square&color=167d66)](https://github.com/JWM0203/FloatLingo/releases/latest)
[![GitHub stars](https://img.shields.io/github/stars/JWM0203/FloatLingo?style=flat-square&logo=github&color=297c71)](https://github.com/JWM0203/FloatLingo/stargazers)
[![MIT](https://img.shields.io/badge/license-MIT-25815f?style=flat-square)](LICENSE)
<a href="https://gitee.com/jwm0302/FloatLingo"><img src="https://img.shields.io/badge/Gitee-国内镜像-C71D23?style=flat-square&logo=gitee" alt="Gitee 国内镜像"></a>
[![小红书开源推文](https://img.shields.io/badge/%E5%B0%8F%E7%BA%A2%E4%B9%A6-%E5%BC%80%E6%BA%90%E6%8E%A8%E6%96%87-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white)](https://xhslink.com/o/4nt9lFUdFdF)
[![小红书视频效果](https://img.shields.io/badge/%E5%B0%8F%E7%BA%A2%E4%B9%A6-%E8%A7%86%E9%A2%91%E6%95%88%E6%9E%9C-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white)](https://xhslink.com/o/6N3rqbA0Id1)

[English](README.md) · **[下载安装版 EXE](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)** · [便携版 ZIP](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64.zip) · [版本说明](https://github.com/JWM0203/FloatLingo/releases/tag/v0.1.3) · [SHA-256](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/SHA256SUMS.txt) · [测试记录](docs/TESTING.md)

[![观看浮译演示，24 秒](docs/media/cover-zh-CN.png)](docs/media/FloatLingo-0.1.0-zh-CN.mp4)

[English demo · MP4](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.0/FloatLingo-0.1.0-en.mp4) · [中文演示 · MP4](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.0/FloatLingo-0.1.0-zh-CN.mp4) · [查看实际窗口](docs/media/expanded.png)

</div>
## 开始用
　　**推荐下载 [Windows x64 安装版 EXE](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64-setup.exe)（1.34 MiB）。** 双击安装，默认勾选「创建桌面快捷方式」。安装后可从桌面或开始菜单打开「浮译 FloatLingo」。仅为当前用户安装，无需管理员权限。<br>
　　想免安装，可下载 [便携版 ZIP](https://github.com/JWM0203/FloatLingo/releases/download/v0.1.3/FloatLingo-0.1.3-windows-x64.zip)（1.68 MiB），解压后运行 `FloatLingo.exe`。两种版本共用同一份设置。升级或切换前，请右键圆钮或托盘图标，选择「退出浮译」。<br>
　　启动后，屏幕右侧会出现一个可拖动的圆钮。**右键任务栏右下角的浮译图标**，可以打开设置、暂停或恢复自动划词、隐藏或显示圆钮、退出浮译。隐藏后，左键点托盘图标即可唤回圆钮。找不到图标时，点时钟旁的向上箭头。<br>
　　普通翻译、Windows 截图识别和云端字幕都由 Rust 桌面程序完成，无需安装 Python。界面使用简体中文，建议使用带中文显示字体的 Windows 11。<br>
　　在文档或网页上选中一句英文，点「翻译」看中文，点「解释」看含义。想跳过这句时，直接划下一句就行。工具条会跟随最后一次选区，优先显示在鼠标松开位置的上方，给下一行留出空间。只划词不会发送请求，也不会覆盖剪贴板。可以先试选下面这句话。

> A good translation preserves the tone and meaning of the original text.

| 选中后 | 点翻译后 | 想了解语境时 |
| --- | --- | --- |
| <img src="docs/media/selection.png" width="210" alt="划词条"> | <img src="docs/media/translation.png" width="340" alt="翻译卡片"> | <img src="docs/media/explain.png" width="340" alt="解释卡片"> |

　　点灰色原文可以展开全文。点图钉让卡片停在原处，按 `Esc` 收起。点左下角的引擎名可以**仅为这一段换个引擎重译**。在译文与解释之间切换会复用当前卡片的结果，关掉卡片就清空。<br>
　　单击圆钮展开输入、截图、字幕。右键圆钮和托盘图标打开的是同一个设置面板。切换入口会保留当前页和未保存的内容。<br>
　　当前版本未签名，下载后可用 `Get-FileHash` 对照发布页的 SHA-256，也可自行编译。
## 快捷键

| 按键 | 操作 |
| --- | --- |
| `Ctrl + Alt + T` | 翻译当前选区，读不到时显示兼容工具条或输入框 |
| `Ctrl + Alt + Q` | 框选屏幕，先看识别结果，再决定是否翻译 |
| `Ctrl + Alt + L` | 打开字幕确认卡，字幕运行中再按一次停止 |
| `Ctrl + Alt + H` | 隐藏或恢复圆钮 |
| `Ctrl + Enter` | 在输入框里提交翻译 |
| `Esc` | 取消截图、收起浮窗或停止字幕 |

　　浮译通过鼠标左键的按下和松开识别拖选与双击，通过 Windows UI Automation 读取选区，不保存鼠标轨迹或选区历史。网页、文档、PDF 阅读器是否可用取决于应用有没有提供可读的文本选区。扫描件、受保护区域和部分自绘控件可能无法读取。可以手动粘贴有权使用的文字，或对允许截取的区域使用截图。设置中可按进程名排除应用。快捷键被占用时，设置底部会显示提示。
## WPS 文字与兼容取词
　　划词和 `Ctrl + Alt + T` 优先读取 Windows 标准选区，都不会触发临时复制。在 WPS 文字的正文或表格里划词时，如果标准接口读不到文字，默认开启的「兼容取词」会尝试直接读取当前文档的选区。成功后就能点「翻译」「解释」或「复制」，无需先按 `Ctrl + C`。<br>
　　仍然读不到文字时，MeetingCopilot、WPS 和部分显示文本光标的自绘区域可显示专用工具条。拖动图形时偶尔也可能出条，点别处即可收起。<br>
　　**框选识别**使用本机 OCR，不碰剪贴板。检测到截图保护，或无法确认 MeetingCopilot 是否允许截屏时，此按钮改为「手动输入」。浮译的预览和译文窗口不会自动继承其他应用的分享保护。<br>
　　**复制取词**会先重试读取 WPS 正文选区。仍取不到时，只有点这个按钮才会尝试向原窗口发送一次 `Ctrl + C`，并尽量还原剪贴板。无法安全暂存时会取消复制。系统历史或同步工具仍可能记录这次复制，有重要剪贴板内容时请选「框选识别」或「手动输入」。<br>
　　两条路径均先在本机预览，确认后再点「翻译」或「解释」。可在「设置与快捷键 → 划词与截图」关闭「兼容取词」。
## 日常翻译与解释
　　右键圆钮进入「设置与快捷键」。建议日常使用有道或 Google，把 DeepSeek 留给解释和需要对照的句子。应用没有内置任何人的 API 密钥，在线服务可能计费。

| 引擎 | 用途与配置 |
| --- | --- |
| Google 公开接口 | 初始默认，适合短文。无需密钥，原文随 HTTPS 请求网址发送，限 2200 个 UTF-8 字节。属于非官方调用方式，可能限流或失效 |
| [有道智云](https://ai.youdao.com/DOCSIRMA/html/trans/api/wbfy/) | 填应用 ID 和应用密钥，使用文本翻译接口与 V3 签名 |
| [Google Cloud](https://docs.cloud.google.com/translate/docs/reference/rest/v2/translate) | 使用已启用 Cloud Translation Basic 的 API 密钥 |
| [DeepSeek Flash](https://api-docs.deepseek.com/api/create-chat-completion/) | 填 DeepSeek 密钥后可点「解释」，也能临时或默认使用 `deepseek-flash` 直译 |
| 本机离线 | 中英双向，使用 CPU。不会自动回退到云端，停用云端解释 |

　　选择在线引擎前，请确认原文可以发送给相应服务。工具按中英文字符比例猜测目标语言，点卡片右上方的双向箭头可切换中文或英语。单次最多 6000 个字符，各服务还可能有自己的限制。
## 图片、字幕与离线包

| 截图后先校对 | 本机离线翻译 | 系统声音双语字幕 |
| --- | --- | --- |
| <img src="docs/media/ocr.png" width="320" alt="识别预览"> | <img src="docs/media/offline.png" width="320" alt="离线结果"> | <img src="docs/media/captions.png" width="365" alt="双语字幕"> |

　　**截图**默认使用 Windows OCR，需要相应系统识别语言包。可在「划词与截图」切换到本机 GPU。GPU 选项需要 NVIDIA、可用的 Conda 环境与 [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 模型。见[模型准备](docs/MODELS.md)。原图只在本机处理。<br>
　　**双语字幕**使用 [阿里云百炼实时识别](https://help.aliyun.com/zh/model-studio/fun-asr-client-events)。在「语音字幕」填百炼密钥。每次点「开始字幕」后，默认播放设备的所有声音都会送到云端，可能包括其他应用。不会打开麦克风。识别定稿后由选定的翻译引擎逐句翻译。即使选择本机翻译，语音识别仍然需要联网。请先取得相关人员同意。<br>
　　**离线翻译**使用 [Argos 的中英模型](https://github.com/argosopentech/argospm-index) 和 CTranslate2。安装 64 位 Python 后，在安装目录 `%LOCALAPPDATA%\Programs\FloatLingo` 或便携版解压后的程序目录运行下面的命令，等下载与校验结束，再选择「本机离线」。首次安装需要网络，模型和运行环境在测试机上共占约 291 MiB。
```powershell
py -3.13 tools/install_offline.py
```
　　离线翻译与 GPU 识别各自按需启动，空闲约五分钟后释放模型进程。安装版和便携版均不包含模型、Python、Electron 或浏览器内核。
## 性能、隐私与测试
　　0.1.3 的 x64 程序约 **3.91 MiB**。0.1.1 版 在一台 Windows 11 测试机上使用 Chrome 和 WPF 文本框连续划词后，程序工作集约 **19 MiB**，不含可选的模型进程。演示视频沿用 0.1.0 的实际窗口，工具条位置与新版略有不同，字幕输入使用合成语音。测试环境、未覆盖项目和复现方法见[测试记录](docs/TESTING.md)。<br>
　　设置保存在 `%APPDATA%\FloatLingo\settings.dpapi`，由当前 Windows 用户的 DPAPI 保护。应用不写翻译历史、截图或录音文件。服务商可能依据各自条款处理请求，敏感文字建议使用本机离线翻译。退出浮译后，安装版可在 Windows「设置 → 应用 → 已安装的应用」中卸载，便携版可直接删除程序目录。两种方式都会保留设置和离线包。要清除这些数据，可另行删除 `%APPDATA%\FloatLingo`。外部 Conda 环境不受影响。
## 源码与许可
　　在 Windows x64 上使用 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK。以下命令只运行普通测试，无需 API 密钥。
```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\FloatLingo.exe
```
　　从已发布的 ZIP 构建安装版并验证覆盖安装、卸载的方法见[安装包测试记录](docs/TESTING.md#windows-installer)。<br>
　　项目代码采用 [MIT 许可](LICENSE)。第三方依赖与单独下载的模型各自遵循原许可。感谢 [MeetingCopilot](https://github.com/JWM0203/MeetingCopilot) 的原生悬浮窗与语音处理实践，以及 [egui](https://github.com/emilk/egui)、[PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 和 [Argos Translate](https://github.com/argosopentech/argos-translate) 项目。
