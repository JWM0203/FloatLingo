# 本机模型准备 · Local models
　　两个组件相互独立。普通划词、手动输入、Windows OCR 和云端字幕在安装版和便携版中都可以使用。安装可选组件之前请先退出浮译。
## 中英离线翻译
　　在安装目录 `%LOCALAPPDATA%\Programs\FloatLingo` 或便携版解压后的程序目录打开 PowerShell。使用 64 位 Python，测试机使用 Python 3.13。安装脚本在当前用户目录创建独立环境，联网下载依赖和两份 [Argos 1.9 模型包](https://github.com/argosopentech/argospm-index)，核对 SHA-256 后只解压推理文件与许可说明。
```powershell
py -3.13 tools/install_offline.py
```
　　启动浮译，右键进入「设置与快捷键」，选择「本机离线」并保存。试译一句英文后切换中文再试。进程首次加载模型会稍慢，空闲约五分钟后退出。离线译文适合快速阅读，专有名词、长句和数字需自行核对。<br>
　　若直连下载慢，可从 [Argos 软件包索引](https://github.com/argosopentech/argospm-index) 取得 `translate-en_zh-1_9.argosmodel` 和 `translate-zh_en-1_9.argosmodel`，将两个文件放在同一目录，再指定该目录。该方式依然需要安装 Python 依赖。校验不匹配时停止安装并核对来源。
```powershell
py -3.13 tools/install_offline.py --assets .\downloads
```
　　离线模型保存在 `%APPDATA%\FloatLingo\offline`。卸载组件时先切回其他引擎并退出，再删除该子目录即可。原始 OPUS 模型的包内说明标注 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)，作者为 Jörg Tiedemann 和 Santhosh Thottingal。原始说明随模型保留。项目的 MIT 许可仅覆盖应用代码。
## 可选的 NVIDIA 截图识别
　　普通电脑可以直接选择 Windows OCR。若启用 GPU，先依据 [PaddlePaddle 安装指引](https://www.paddlepaddle.org.cn/install/quick) 在独立 Conda 环境中安装与驱动匹配的 GPU 版本。测试组合为 Python 3.11、PaddlePaddle GPU 3.3.1、[PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) 3.6.0 和 RTX 5070 Ti Laptop GPU。已有环境可跳过创建步骤，避免改动其他项目环境。
```powershell
conda create -n paddleocr python=3.11 -y
conda activate paddleocr
```
　　按照官网所选 CUDA 对应的命令安装 GPU 版 PaddlePaddle 后，再执行下列命令预下载移动端识别模型。最后一条命令需要联网。若已有同名环境与模型，只需核对文件是否存在。
```powershell
python -m pip install paddleocr==3.6.0
python -c "import paddle as p; print(p.device.is_compiled_with_cuda(), p.device.cuda.device_count())"
python -c "from paddleocr import PaddleOCR; PaddleOCR(device='gpu:0',text_detection_model_name='PP-OCRv5_mobile_det',text_recognition_model_name='PP-OCRv5_mobile_rec',use_doc_orientation_classify=False,use_doc_unwarping=False,use_textline_orientation=False)"
```
　　在 `%USERPROFILE%\.paddlex\official_models` 下检查 `PP-OCRv5_mobile_det`、`PP-OCRv5_mobile_rec` 两个目录是否各有完整模型和 `inference.pdiparams`。在「划词与截图」启用 GPU，填入环境名并保存。应用会从 `CONDA_EXE`、常规安装位置或 `PATH` 查找 `conda.exe`。应用不会在识别过程中替你安装依赖或切换到别的引擎。
## English setup

The two workers are optional and independent. Exit FloatLingo before installing. For CPU translation use 64-bit Python 3.13 and the first command above. The script creates a virtual environment under the user's FloatLingo directory, installs binary wheels, verifies both Argos archives, and keeps their metadata and original notices. If you already have the model archives, supply their folder through `--assets`. Select **本机离线** in settings. The source models credit Jörg Tiedemann and Santhosh Thottingal, OPUS-MT, under CC BY 4.0 according to the package READMEs. No weights ship with FloatLingo.

For NVIDIA OCR, use the Conda commands above if you need a new environment. Follow [PaddlePaddle's installer](https://www.paddlepaddle.org.cn/install/quick) for a GPU build matching your driver. Then run the three Python commands to install PaddleOCR, check CUDA and prefetch both mobile models. Check the detection and recognition folders above, then switch on GPU OCR in the second settings tab and enter the environment name. FloatLingo expects preinstalled models on device 0. There is no automatic engine substitution. Windows OCR remains selectable if the GPU runtime is unavailable.
