//! `rr catalog <out.json>`            the catalog with all presets
//! `rr batch <jobs.json> [threads]`   plays projects into wave files (32 bit float)
//! `rr game <project.json> <out.rtsong>`
//!
//! A job: `{ "project": "x.json", "out": "x.wav", "rate": 48000, "only": [1, 2], "range": [0, 3840] }`.
//! Nothing here opens a sound card: the results are files to measure and to look at.
use vodkadaw_engine::model::Project;
use vodkadaw_engine::{Bank, Sound, catalog, export, render};
use serde::Deserialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Deserialize)]
struct Job {
    project: String,
    out: String,
    #[serde(default)]
    rate: Option<f32>,
    #[serde(default)]
    only: Option<Vec<u32>>,
    #[serde(default)]
    range: Option<(u32, u32)>,
}

fn load(path: &str) -> Result<Project, String> {
    let text = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_slice(&text).map_err(|e| format!("{path}: {e}"))
}

fn wav(sound: &Sound) -> Vec<u8> {
    let bytes = sound.data.len() * 4;
    let ch = sound.channels as u32;
    let mut out = Vec::with_capacity(44 + bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&(ch as u16).to_le_bytes());
    out.extend_from_slice(&sound.rate.to_le_bytes());
    out.extend_from_slice(&(sound.rate * ch * 4).to_le_bytes());
    out.extend_from_slice(&((ch * 4) as u16).to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(bytes as u32).to_le_bytes());
    for v in &sound.data {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn one(job: &Job) -> Result<f64, String> {
    let p = load(&job.project)?;
    let sound = render(&p, &Bank::new(), job.rate.unwrap_or(48_000.0), job.range, job.only.as_deref(), &mut |_| true);
    std::fs::write(&job.out, wav(&sound)).map_err(|e| format!("{}: {e}", job.out))?;
    Ok(sound.seconds())
}

fn batch(path: &str, threads: usize) -> Result<(), String> {
    let text = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let jobs: Vec<Job> = serde_json::from_slice(&text).map_err(|e| format!("{path}: {e}"))?;
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, 8) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    if let Err(e) = one(job) {
                        if let Ok(mut list) = failed.lock() {
                            list.push(e);
                        }
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_default();
    println!("{} of {} played", jobs.len() - failed.len(), jobs.len());
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["catalog", out] => {
            let json = serde_json::to_string(&catalog()).map_err(|e| e.to_string())?;
            std::fs::write(out, json).map_err(|e| format!("{out}: {e}"))
        }
        ["batch", jobs] => batch(jobs, 3),
        ["batch", jobs, threads] => batch(jobs, threads.parse().unwrap_or(3)),
        ["game", project, out] => {
            let song = export::game(&load(project)?, &Bank::new(), &mut |_| true)?;
            std::fs::write(out, &song.bytes).map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: {} bytes, {} notes of the missing line", song.bytes.len(), song.header["cues"].as_array().map_or(0, Vec::len));
            Ok(())
        }
        _ => Err("rr catalog <out.json> | rr batch <jobs.json> [threads] | rr game <project.json> <out.rtsong>".to_string()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
