//! Explicit opt-in provider tests. Only public sample text or a developer-supplied fixture is sent.
use super::{
    audio,
    config::{Provider, Settings},
    ocr,
    translate::{request, Target},
};
use std::sync::atomic::AtomicBool;
#[test]
#[ignore]
fn real_translators() {
    let mut cfg = Settings::load().unwrap();
    for p in [
        Provider::Google,
        Provider::DeepSeek,
        Provider::Youdao,
        Provider::Cloud,
    ] {
        if !cfg.ready(p) {
            println!("{} not configured", p.label());
            continue;
        }
        cfg.provider = p;
        let text = request(
            &cfg,
            "The first train leaves at nine.",
            Target::Zh,
            false,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        println!("{} {text}", p.label());
        assert!(text.contains('车') || text.contains('列'));
    }
    cfg.provider = Provider::Google;
    let text = request(
        &cfg,
        "Zero-shot learning",
        Target::Zh,
        true,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    println!("explanation {text}");
    assert!(text.contains('样') || text.contains('学'));
}
#[test]
#[ignore]
fn local_pair() {
    let cfg = Settings {
        provider: Provider::Offline,
        ..Default::default()
    };
    for (s, t) in [
        ("Where is the train station?", Target::Zh),
        ("今天是个好日子。", Target::En),
    ] {
        let text = request(&cfg, s, t, false, &AtomicBool::new(false), |_| {}).unwrap();
        println!("{text}");
        assert!(text.len() > 3 && text != s && !text.contains('▁'));
    }
}
fn sample() -> image::RgbaImage {
    image::open(std::env::var_os("FL_FIXTURE_IMAGE").unwrap())
        .unwrap()
        .to_rgba8()
}
#[test]
#[ignore]
fn system_ocr() {
    let text = ocr::system(&sample()).unwrap();
    println!("{text}");
    assert_eq!(text.trim(), "The next train to London leaves at nine.");
}
#[test]
#[ignore]
fn cuda_ocr() {
    let w = ocr::Pool::new();
    for _ in 0..2 {
        let start = std::time::Instant::now();
        let text = w.predict("paddleocr", sample()).unwrap();
        println!("{text} {:?}", start.elapsed());
        assert_eq!(text.trim(), "The next train to London leaves at nine.");
    }
}
#[test]
#[ignore]
fn live_speech() {
    let pcm = std::fs::read(std::env::var_os("FL_FIXTURE_PCM").unwrap()).unwrap();
    let cfg = Settings::load().unwrap();
    let mut result = String::new();
    audio::run(
        &cfg,
        &AtomicBool::new(false),
        |ev| {
            if let audio::Event::Words {
                line,
                finalized: true,
            } = ev
            {
                result.push_str(&line)
            }
        },
        Some(&pcm),
    )
    .unwrap();
    println!("ASR {result}");
    assert_eq!(result.trim(), "The next train to London leaves at nine.");
    let text = request(
        &cfg,
        &result,
        Target::Zh,
        false,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    println!("Subtitle {text}");
    assert!(text.contains('车') || text.contains('列'));
}
