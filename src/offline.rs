use crate::{config, translate::Target};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::{io::OwnedHandle, process::CommandExt},
    process::{Child, ChildStdout, Command, Stdio},
    sync::{mpsc, OnceLock},
    time::Duration,
};
const FAIL: &str = "离线翻译未就绪。请先按说明安装中英模型。内容未转交在线服务。";
struct Engine {
    child: Child,
    reader: BufReader<ChildStdout>,
    _job: OwnedHandle,
}
impl Engine {
    fn start() -> Result<Self, String> {
        let exe = config::home()?.join("offline/runtime/Scripts/python.exe");
        if !exe.is_file() {
            return Err(FAIL.into());
        }
        let mut child = Command::new(exe)
            .args([
                "-I",
                "-u",
                "-X",
                "utf8",
                "-c",
                include_str!("../models/offline.py"),
            ])
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env_remove("DEEPSEEK_API_KEY")
            .env_remove("DASHSCOPE_API_KEY")
            .env_remove("YOUDAO_APP_SECRET")
            .env_remove("GH_TOKEN")
            .spawn()
            .map_err(|_| FAIL)?;
        let guard = crate::ocr::job(&child)
            .inspect_err(|_| {
                let _ = child.kill();
                let _ = child.wait();
            })
            .map_err(|_| FAIL)?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        Ok(Self {
            child,
            reader,
            _job: guard,
        })
    }
    fn translate(&mut self, text: &str, language: Target) -> Result<String, String> {
        let direction = if language == Target::Zh {
            "en_zh"
        } else {
            "zh_en"
        };
        let w = self.child.stdin.as_mut().unwrap();
        writeln!(
            w,
            "{}",
            serde_json::json!({"text":text,"direction":direction})
        )
        .and_then(|_| w.flush())
        .map_err(|_| FAIL)?;
        let mut buf = String::new();
        self.reader.read_line(&mut buf).map_err(|_| FAIL)?;
        let s = serde_json::from_str::<String>(&buf).map_err(|_| FAIL)?;
        if s.trim().is_empty() {
            Err(FAIL.into())
        } else {
            Ok(s)
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
type Task = (String, Target, mpsc::Sender<Result<String, String>>);
pub fn request(s: &str, lang: Target) -> Result<String, String> {
    static TX: OnceLock<mpsc::SyncSender<Task>> = OnceLock::new();
    let queue = TX.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<Task>(4);
        std::thread::spawn(move || {
            let mut worker: Option<Engine> = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(300)) {
                    Ok((s, l, ch)) => {
                        let res = (|| {
                            if worker.is_none() {
                                worker = Some(Engine::start()?)
                            }
                            worker.as_mut().unwrap().translate(&s, l)
                        })();
                        if res.is_err() {
                            worker = None;
                        }
                        let _ = ch.send(res);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => worker = None,
                    Err(_) => break,
                }
            }
        });
        tx
    });
    let (tx, rx) = mpsc::channel();
    queue
        .try_send((s.to_owned(), lang, tx))
        .map_err(|_| "离线翻译仍在处理上一段，请稍后重试。")?;
    rx.recv_timeout(Duration::from_secs(60))
        .map_err(|_| FAIL.to_owned())?
}
