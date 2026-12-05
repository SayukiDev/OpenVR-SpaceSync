// SPDX-License-Identifier: AGPL-3.0-only
// Async WAV voice cue worker (mirrors src/overlay/Sound.cpp).

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};

use crate::i18n::Lang;

const VOLUME: f32 = 0.5;
const TAIL_SECONDS: f64 = 0.1;
const SILENCE_RATIO: f64 = 0.02;

struct QueueState {
    running: bool,
    generation: u64,
    lang: Lang,
    queue: VecDeque<(String, u64)>,
}

pub struct SoundPlayer {
    state: Arc<(Mutex<QueueState>, Condvar)>,
    abort: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SoundPlayer {
    pub fn start(exe_dir: PathBuf) -> Self {
        let state = Arc::new((
            Mutex::new(QueueState {
                running: true,
                generation: 0,
                lang: Lang::English,
                queue: VecDeque::new(),
            }),
            Condvar::new(),
        ));
        let abort = Arc::new(AtomicBool::new(false));

        let st = state.clone();
        let ab = abort.clone();
        let worker = thread::Builder::new()
            .name("spacesync-sound".into())
            .spawn(move || worker_loop(exe_dir, st, ab))
            .ok();

        Self {
            state,
            abort,
            worker,
        }
    }

    pub fn set_language(&self, lang: Lang) {
        if let Ok(mut q) = self.state.0.lock() {
            q.lang = lang;
        }
    }

    pub fn play(&self, name: &str) {
        if let Ok(mut q) = self.state.0.lock() {
            if !q.running {
                return;
            }
            let generation = q.generation;
            q.queue.push_back((name.to_string(), generation));
        }
        self.state.1.notify_one();
    }

    pub fn clear_queue(&self) {
        if let Ok(mut q) = self.state.0.lock() {
            q.queue.clear();
            q.generation = q.generation.wrapping_add(1);
        }
    }

    pub fn stop(&self) {
        self.clear_queue();
        self.abort.store(true, Ordering::Relaxed);
    }
}

impl Drop for SoundPlayer {
    fn drop(&mut self) {
        if let Ok(mut q) = self.state.0.lock() {
            q.running = false;
            q.queue.clear();
        }
        self.abort.store(true, Ordering::Relaxed);
        self.state.1.notify_all();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn worker_loop(
    exe_dir: PathBuf,
    state: Arc<(Mutex<QueueState>, Condvar)>,
    abort: Arc<AtomicBool>,
) {
    let mut cache: HashMap<String, Option<Vec<u8>>> = HashMap::new();
    let stream = rodio::OutputStream::try_default().ok();

    loop {
        let (name, generation, lang) = {
            let Ok(mut q) = state.0.lock() else {
                return;
            };
            while q.running && q.queue.is_empty() {
                let Ok(next) = state.1.wait(q) else {
                    return;
                };
                q = next;
            }
            if !q.running {
                return;
            }
            let Some((name, generation)) = q.queue.pop_front() else {
                continue;
            };
            (name, generation, q.lang)
        };

        let wav = load_cue(&exe_dir, &mut cache, lang, &name);
        let Some(wav_bytes) = wav else {
            continue;
        };

        {
            let Ok(q) = state.0.lock() else {
                return;
            };
            if !q.running || generation != q.generation {
                continue;
            }
        }

        let Some((_, ref handle)) = stream else {
            continue;
        };

        abort.store(false, Ordering::Relaxed);
        let Ok(sink) = rodio::Sink::try_new(handle) else {
            continue;
        };
        let Ok(decoder) = rodio::Decoder::new_wav(Cursor::new(wav_bytes.clone())) else {
            continue;
        };
        sink.set_volume(VOLUME);
        sink.append(decoder);
        while !sink.empty() {
            if abort.load(Ordering::Relaxed) {
                sink.stop();
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn load_cue(
    exe_dir: &Path,
    cache: &mut HashMap<String, Option<Vec<u8>>>,
    lang: Lang,
    name: &str,
) -> Option<Vec<u8>> {
    if lang == Lang::Ukrainian {
        let uk_key = format!("uk/{name}");
        if let Some(bytes) = load_file(exe_dir, cache, &uk_key) {
            return Some(bytes);
        }
    }
    load_file(exe_dir, cache, name)
}

fn load_file(
    exe_dir: &Path,
    cache: &mut HashMap<String, Option<Vec<u8>>>,
    name: &str,
) -> Option<Vec<u8>> {
    if let Some(existing) = cache.get(name) {
        return existing.clone();
    }
    let candidates = [
        exe_dir.join("sound").join(format!("{name}.wav")),
        exe_dir.join("src/sound").join(format!("{name}.wav")),
    ];
    let mut loaded = None;
    for path in candidates {
        if let Ok(mut bytes) = std::fs::read(&path) {
            trim_wav_tail(&mut bytes);
            loaded = Some(bytes);
            break;
        }
    }
    cache.insert(name.to_string(), loaded.clone());
    loaded
}

fn trim_wav_tail(wav: &mut Vec<u8>) {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return;
    }
    let mut pos = 12usize;
    let mut format = 0u16;
    let mut channels = 1u16;
    let mut rate = 44100u32;
    let mut bits = 0u16;
    while pos + 8 <= wav.len() {
        let mut size = u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        if pos + 8 + size > wav.len() {
            size = wav.len() - pos - 8;
        }
        let tag = &wav[pos..pos + 4];
        if tag == b"fmt " && size >= 16 {
            let b = &wav[pos + 8..pos + 8 + size];
            format = u16::from_le_bytes([b[0], b[1]]);
            channels = u16::from_le_bytes([b[2], b[3]]);
            rate = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            bits = u16::from_le_bytes([b[14], b[15]]);
        } else if tag == b"data" {
            if format == 1 && bits == 16 && channels > 0 {
                let data_start = pos + 8;
                let count = size / 2;
                let mut peak = 0i32;
                for i in 0..count {
                    let s = i16::from_le_bytes([wav[data_start + i * 2], wav[data_start + i * 2 + 1]]) as i32;
                    peak = peak.max(s.abs());
                }
                let threshold = (peak as f64 * SILENCE_RATIO) as i32;
                let mut last = 0usize;
                for i in 0..count {
                    let s = i16::from_le_bytes([wav[data_start + i * 2], wav[data_start + i * 2 + 1]]) as i32;
                    if s.abs() > threshold {
                        last = i;
                    }
                }
                let ch = channels as usize;
                let mut keep = last + 1 + ((TAIL_SECONDS * rate as f64) as usize) * ch;
                keep -= keep % ch;
                if keep < count {
                    let new_size = keep * 2;
                    wav[pos + 4..pos + 8].copy_from_slice(&(new_size as u32).to_le_bytes());
                    wav.truncate(data_start + new_size + (new_size & 1));
                    let riff_len = (wav.len() - 8) as u32;
                    wav[4..8].copy_from_slice(&riff_len.to_le_bytes());
                }
            }
            return;
        }
        pos += 8 + size + (size & 1);
    }
}
