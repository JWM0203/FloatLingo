//! Streaming recognition of a playback endpoint. Never enumerate or open microphone devices.
use crate::config::Settings;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde_json::{json, Value};
use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Message, WebSocket};
type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
const WS_ERR: &str = "语音连接中断。请检查百炼实时语音服务与网络。";
const PLAY_ERR: &str = "无法打开默认播放设备，请检查系统声音输出。";
const FRAME: usize = 3200; // 100ms, 16-bit mono PCM at 16 kHz
pub const DEFAULT: &str = "wss://dashscope.aliyuncs.com/api-ws/v1/inference";
pub enum Event {
    Ready,
    Words { line: String, finalized: bool },
}
fn endpoint(url: &str) -> Result<String, String> {
    if url.is_empty() {
        return Ok(DEFAULT.to_string());
    }
    let parsed = reqwest::Url::parse(url).map_err(|_| "语音地址格式无效。")?;
    let host = parsed.host_str().unwrap_or("");
    if parsed.scheme() != "wss"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !(host == "dashscope.aliyuncs.com"
            || host == "dashscope-intl.aliyuncs.com"
            || host.ends_with(".maas.aliyuncs.com"))
        || parsed.path() != "/api-ws/v1/inference"
        || parsed.port().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("仅支持百炼官方或专属的实时语音 WSS 地址。".into());
    }
    Ok(parsed.to_string())
}
struct Convert {
    phase: u32,
    sum: f32,
    count: u32,
    pcm: Vec<u8>,
}
impl Convert {
    fn new() -> Self {
        Self {
            phase: 0,
            sum: 0.,
            count: 0,
            pcm: Vec::with_capacity(FRAME),
        }
    }
    fn input<T: cpal::Sample>(
        &mut self,
        buf: &[T],
        channels: usize,
        rate: u32,
        mut send: impl FnMut(Vec<u8>),
    ) where
        f32: cpal::FromSample<T>,
    {
        for row in buf.chunks_exact(channels) {
            let s = row.iter().map(|x| x.to_sample::<f32>()).sum::<f32>() / channels as f32;
            self.sum += s;
            self.count += 1;
            self.phase += 16000;
            if self.phase >= rate {
                let v = ((self.sum / self.count as f32).clamp(-1., 1.) * 32767.) as i16;
                self.sum = 0.;
                self.count = 0;
                while self.phase >= rate {
                    self.phase -= rate;
                    self.pcm.extend_from_slice(&v.to_le_bytes());
                    if self.pcm.len() == FRAME {
                        send(std::mem::replace(&mut self.pcm, Vec::with_capacity(FRAME)));
                    }
                }
            }
        }
    }
}
pub fn output_name() -> Option<String> {
    cpal::default_host().default_output_device()?.name().ok()
}
fn output() -> Result<(cpal::Stream, Receiver<Vec<u8>>), String> {
    let dev = cpal::default_host()
        .default_output_device()
        .ok_or(PLAY_ERR)?;
    let spec = dev.default_output_config().map_err(|_| PLAY_ERR)?;
    let cfg = spec.config();
    let rate = cfg.sample_rate.0;
    let channels = cfg.channels as usize;
    let (tx, rx) = mpsc::sync_channel(12);
    let err = tx.clone();
    let mut cv = Convert::new();
    macro_rules! device_stream {
        ($ty:ty) => {
            dev.build_input_stream(
                &cfg,
                move |data: &[$ty], _| {
                    cv.input(data, channels, rate, |v| {
                        let _ = tx.try_send(v);
                    })
                },
                move |_| {
                    let _ = err.try_send(vec![]);
                },
                None,
            )
        };
    }
    // On WASAPI, CPAL opens an OUTPUT device as input using AUDCLNT_STREAMFLAGS_LOOPBACK.
    let stream = match spec.sample_format() {
        cpal::SampleFormat::F32 => device_stream!(f32),
        cpal::SampleFormat::I16 => device_stream!(i16),
        cpal::SampleFormat::I32 => device_stream!(i32),
        _ => return Err(PLAY_ERR.into()),
    }
    .map_err(|_| PLAY_ERR)?;
    stream.play().map_err(|_| PLAY_ERR)?;
    Ok((stream, rx))
}
fn connect(cfg: &Settings) -> Result<Socket, String> {
    let addr = endpoint(&cfg.speech_url)?;
    if cfg.speech.trim().is_empty() {
        return Err("请在设置中填写百炼 API Key。".into());
    }
    let mut req = addr.into_client_request().map_err(|_| WS_ERR)?;
    req.headers_mut().insert(
        "Authorization",
        format!("Bearer {}", cfg.speech.trim())
            .parse()
            .map_err(|_| "语音密钥格式无效。")?,
    );
    let host = req.uri().host().ok_or(WS_ERR)?;
    let mut tcp = None;
    for resolved in (host, 443).to_socket_addrs().map_err(|_| WS_ERR)?.take(3) {
        if let Ok(conn) = TcpStream::connect_timeout(&resolved, Duration::from_secs(4)) {
            tcp = Some(conn);
            break;
        }
    }
    let tcp = tcp.ok_or(WS_ERR)?;
    tcp.set_read_timeout(Some(Duration::from_secs(9)))
        .map_err(|_| WS_ERR)?;
    tcp.set_write_timeout(Some(Duration::from_secs(6)))
        .map_err(|_| WS_ERR)?;
    let (mut ws, _) = tungstenite::client_tls(req, tcp)
        .map_err(|_| "无法建立语音连接，请检查服务地址和密钥。")?;
    let raw = match ws.get_mut() {
        MaybeTlsStream::NativeTls(t) => t.get_mut(),
        _ => return Err(WS_ERR.into()),
    };
    raw.set_read_timeout(Some(Duration::from_millis(35)))
        .map_err(|_| WS_ERR)?;
    Ok(ws)
}
fn receive(ws: &mut Socket) -> Result<Option<Value>, String> {
    match ws.read() {
        Ok(Message::Text(s)) => serde_json::from_str(&s)
            .map(Some)
            .map_err(|_| WS_ERR.into()),
        Ok(Message::Close(_)) => Err(WS_ERR.into()),
        Ok(_) => Ok(None),
        Err(tungstenite::Error::Io(e))
            if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
        {
            Ok(None)
        }
        _ => Err(WS_ERR.into()),
    }
}
pub fn run(
    cfg: &Settings,
    stop: &AtomicBool,
    mut notify: impl FnMut(Event),
    sample: Option<&[u8]>,
) -> Result<(), String> {
    let mut ws = connect(cfg)?;
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let header = |a: &str| json!({"action":a,"task_id":id,"streaming":"duplex"});
    let init = json!({"header":header("run-task"),"payload":{"task_group":"audio","task":"asr","function":"recognition","model":"fun-asr-realtime","input":{},"parameters":{"sample_rate":16000,"format":"pcm"}}});
    ws.send(Message::text(init.to_string()))
        .map_err(|_| WS_ERR)?;
    let begin = Instant::now();
    loop {
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        if begin.elapsed() > Duration::from_secs(10) {
            return Err(WS_ERR.into());
        }
        if let Some(v) = receive(&mut ws)? {
            match v["header"]["event"].as_str() {
                Some("task-started") => break,
                Some("task-failed") => {
                    return Err("语音服务拒绝了启动请求，请检查语音模型权限和余额。".into())
                }
                _ => (),
            }
        }
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let capture = if sample.is_none() {
        Some(output()?)
    } else {
        None
    };
    notify(Event::Ready);
    let mut next = Instant::now();
    let mut cursor = 0;
    let mut draining = None;
    let mut last_final = None;
    loop {
        if stop.load(Ordering::Acquire) {
            break;
        }
        if let Some((_, rx)) = &capture {
            match rx.try_recv() {
                Ok(bytes) => {
                    if bytes.is_empty() {
                        return Err(PLAY_ERR.into());
                    }
                    ws.send(Message::binary(bytes)).map_err(|_| WS_ERR)?;
                    next = Instant::now() + Duration::from_millis(180);
                }
                Err(mpsc::TryRecvError::Disconnected) => return Err(PLAY_ERR.into()),
                _ if Instant::now() >= next => {
                    ws.send(Message::binary(vec![0; FRAME]))
                        .map_err(|_| WS_ERR)?;
                    next = Instant::now() + Duration::from_millis(100);
                }
                _ => (),
            }
        } else if let Some(data) = sample {
            if let Some(deadline) = draining {
                if Instant::now() > deadline {
                    return Err(WS_ERR.into());
                }
            } else if Instant::now() >= next {
                if cursor >= data.len() {
                    draining = Some(Instant::now() + Duration::from_secs(9));
                    ws.send(Message::text(
                        json!({"header":header("finish-task"),"payload":{"input":{}}}).to_string(),
                    ))
                    .map_err(|_| WS_ERR)?;
                } else {
                    let end = (cursor + FRAME).min(data.len());
                    ws.send(Message::binary(data[cursor..end].to_vec()))
                        .map_err(|_| WS_ERR)?;
                    cursor = end;
                    next += Duration::from_millis(100);
                }
            }
        }
        if let Some(v) = receive(&mut ws)? {
            match v["header"]["event"].as_str() {
                Some("task-failed") => return Err("语音识别失败，请检查服务额度和音频。".into()),
                Some("task-finished") => break,
                Some("result-generated") => {
                    let val = &v["payload"]["output"]["sentence"];
                    let line = val["text"].as_str().unwrap_or("").trim();
                    let finalized = val["sentence_end"] == true;
                    let mark = val["sentence_id"]
                        .as_u64()
                        .or_else(|| val["begin_time"].as_u64());
                    if val["heartbeat"] != true
                        && !line.is_empty()
                        && (mark.is_none() || mark != last_final)
                    {
                        if finalized {
                            last_final = mark
                        }
                        notify(Event::Words {
                            line: line.into(),
                            finalized,
                        });
                    }
                }
                _ => (),
            }
        }
    }
    drop(capture);
    if sample.is_none() {
        let _ = ws.send(Message::text(
            json!({"header":header("finish-task"),"payload":{"input":{}}}).to_string(),
        ));
    }
    let _ = ws.close(None);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rate() {
        for hz in [44100usize, 48000] {
            let mut size = 0;
            Convert::new().input(&vec![0.5f32; hz * 2], 2, hz as _, |p| size += p.len());
            assert_eq!(size, 32000);
        }
    }
    #[test]
    fn limits() {
        assert!(endpoint("wss://invalid.example/api-ws/v1/inference").is_err());
        assert_eq!(endpoint("").unwrap(), DEFAULT);
    }
    #[test]
    #[ignore]
    fn real_device_local_only() {
        let (_audio, rx) = output().unwrap();
        let _ = rx.recv_timeout(Duration::from_millis(450));
    }
}
