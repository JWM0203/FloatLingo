use image::RgbaImage;
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Duration,
};
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};
use windows_sys::Win32::System::JobObjects::*;
const GPU_ERR: &str =
    "本机 GPU 识别未就绪。请检查 Conda 环境、CUDA 和离线模型，或在设置中选择 Windows OCR。";
const NATIVE_ERR: &str = "Windows OCR 不可用。请检查系统语言包中的文字识别功能。";
pub fn png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|_| "图片编码失败。")?;
    Ok(out.into_inner())
}
// Windows OCR is sensitive to blue selection backgrounds and tiny screen fonts.
// Normalize local contrast, switch dark backgrounds to light and enlarge small clips.
fn normalize(img: &RgbaImage, max: u32) -> RgbaImage {
    let mut gray = image::imageops::grayscale(img);
    let white = gray.as_raw().iter().filter(|&&v| v >= 245).count();
    if img.width().max(img.height()) <= max
        && img.height() >= 80
        && white * 100 > gray.as_raw().len() * 92
    {
        return img.clone();
    }
    let dark = gray.as_raw().iter().filter(|&&p| p < 120).count() > gray.as_raw().len() / 2;
    for p in gray.as_mut() {
        let x = if dark { 255 - *p } else { *p };
        *p = ((i32::from(x) - 48) * 255 / 132).clamp(0, 255) as u8;
    }
    let mut image = image::DynamicImage::ImageLuma8(gray);
    let largest = img.width().max(img.height());
    if largest > max {
        image = image.thumbnail(max, max)
    } else if largest <= max.min(2700) / 2 && img.height() <= 700 {
        image = image.resize_exact(
            img.width() * 2,
            img.height() * 2,
            image::imageops::FilterType::Triangle,
        );
    }
    image.into_rgba8()
}
pub fn system(img: &RgbaImage) -> Result<String, String> {
    fn inner(img: &RgbaImage) -> windows::core::Result<String> {
        let max = OcrEngine::MaxImageDimension()?;
        let frame = normalize(img, max);
        let writer = DataWriter::new()?;
        let mut bgra = frame.as_raw().clone();
        for p in bgra.chunks_exact_mut(4) {
            p.swap(0, 2)
        }
        writer.WriteBytes(&bgra)?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            frame.width() as _,
            frame.height() as _,
        )?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let result = engine.RecognizeAsync(&bmp)?.get()?;
        let mut lines = vec![];
        for l in result.Lines()? {
            lines.push(l.Text()?.to_string())
        }
        Ok(lines.join("\n"))
    }
    unsafe {
        use windows::Win32::System::WinRT::*;
        RoInitialize(RO_INIT_MULTITHREADED).map_err(|_| NATIVE_ERR)?;
        let output = inner(img).map_err(|_| NATIVE_ERR.to_string());
        RoUninitialize();
        output
    }
}
pub(crate) fn job(child: &Child) -> Result<OwnedHandle, String> {
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return Err(GPU_ERR.into());
        }
        let owner = OwnedHandle::from_raw_handle(handle);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
        {
            return Err(GPU_ERR.into());
        }
        Ok(owner)
    }
}
struct Worker {
    proc: Child,
    rx: Receiver<String>,
    _job: OwnedHandle,
    env: String,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.proc.kill();
        let _ = self.proc.wait();
    }
}
impl Worker {
    fn start(env: &str) -> Result<Self, String> {
        if env.is_empty()
            || !env
                .chars()
                .all(|x| x.is_ascii_alphanumeric() || "-_.".contains(x))
        {
            return Err("请填写 Conda 环境名称。".into());
        }
        use std::{env as vars, path::PathBuf};
        let exe = vars::var_os("CONDA_EXE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file())
            .or_else(|| {
                ["ProgramData", "USERPROFILE", "LOCALAPPDATA"]
                    .into_iter()
                    .filter_map(vars::var_os)
                    .flat_map(|base| {
                        ["miniconda3", "anaconda3"]
                            .map(|f| PathBuf::from(&base).join(f).join("Scripts/conda.exe"))
                    })
                    .find(|p| p.is_file())
            })
            .or_else(|| {
                vars::var_os("PATH").and_then(|v| {
                    vars::split_paths(&v)
                        .filter(|p| p.is_absolute())
                        .map(|d| d.join("conda.exe"))
                        .find(|p| p.is_file())
                })
            })
            .ok_or(GPU_ERR)?;
        let mut cmd = Command::new(exe);
        cmd.args([
            "run",
            "--no-capture-output",
            "-n",
            env,
            "python",
            "-I",
            "-u",
            "-X",
            "utf8",
            "-c",
            "import sys;exec(sys.stdin.buffer.read(int(sys.stdin.buffer.readline())))",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        for name in [
            "DEEPSEEK_API_KEY",
            "DASHSCOPE_API_KEY",
            "YOUDAO_APP_ID",
            "YOUDAO_APP_SECRET",
            "GH_TOKEN",
            "GITHUB_TOKEN",
        ] {
            cmd.env_remove(name);
        }
        let mut proc = cmd.spawn().map_err(|_| GPU_ERR)?;
        let guard = job(&proc).inspect_err(|_| {
            let _ = proc.kill();
            let _ = proc.wait();
        })?;
        let (tx, rx) = mpsc::channel();
        let reader = proc.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(reader).lines().map_while(Result::ok) {
                if let Some(s) = line.strip_prefix("FL1 ") {
                    if let Ok(v) = serde_json::from_str::<String>(s) {
                        if tx.send(v).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let mut worker = Self {
            proc,
            rx,
            _job: guard,
            env: env.to_string(),
        };
        let script = include_bytes!("../models/ocr.py");
        let w = worker.proc.stdin.as_mut().unwrap();
        writeln!(w, "{}", script.len())
            .and_then(|_| w.write_all(script))
            .map_err(|_| GPU_ERR)?;
        Ok(worker)
    }
    fn predict(&mut self, img: &RgbaImage) -> Result<String, String> {
        let bytes = png(img)?;
        let w = self.proc.stdin.as_mut().unwrap();
        w.write_all(&(bytes.len() as u32).to_le_bytes())
            .and_then(|_| w.write_all(&bytes))
            .and_then(|_| w.flush())
            .map_err(|_| GPU_ERR)?;
        self.rx
            .recv_timeout(Duration::from_secs(55))
            .map_err(|_| GPU_ERR.into())
    }
}
type Task = (String, RgbaImage, mpsc::Sender<Result<String, String>>);
#[derive(Clone)]
pub struct Pool(mpsc::Sender<Task>);
impl Pool {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Task>();
        std::thread::spawn(move || {
            let mut worker: Option<Worker> = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(300)) {
                    Ok((env, img, reply)) => {
                        let answer = (|| {
                            if worker.as_ref().is_none_or(|w| w.env != env) {
                                worker = Some(Worker::start(&env)?);
                            }
                            worker.as_mut().unwrap().predict(&img)
                        })();
                        if answer.is_err() {
                            worker = None;
                        }
                        let _ = reply.send(answer);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => worker = None,
                    Err(_) => break,
                }
            }
        });
        Self(tx)
    }
    pub fn predict(&self, env: &str, img: RgbaImage) -> Result<String, String> {
        let (tx, rx) = mpsc::channel();
        self.0
            .send((env.to_owned(), img, tx))
            .map_err(|_| GPU_ERR)?;
        rx.recv_timeout(Duration::from_secs(65))
            .map_err(|_| GPU_ERR.to_owned())?
    }
}
