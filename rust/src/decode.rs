// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Decodes a loop file into 48 kHz, every channel kept (symphonia: WAV, AIFF, FLAC, MP3, AAC / M4A, ALAC, Ogg
//! Vorbis), and reads its length and channels without a decode (for the list of the library).
//!
//! Kept wide: the cart players fold a file to stereo; a loop file's 1 … 16 channels (5.1 crowd beds, 8-track stems)
//! stay apart here.
//!
//! Why a separate file: the codecs are one job, and only this file uses symphonia. Used by: store.rs, player.rs.

use crate::multi::{Wide, CHANNELS};
use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// The file extensions that the library lists. Why: the scan skips other files.
pub const EXTS: [&str; 10] = ["wav", "wave", "aif", "aiff", "flac", "mp3", "m4a", "aac", "ogg", "oga"];

/// Opens a file and probes its container. Why: `seconds` and `decode` both need the format reader.
fn open(path: &Path) -> Result<Box<dyn FormatReader>, String> {
    let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(f), Default::default());
    let mut hint = Hint::new();
    if let Some(x) = path.extension().and_then(|x| x.to_str()) {
        hint.with_extension(x);
    }
    let p = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(p.format)
}

/// Gives the length in seconds and the channels from the container (0 when the container does not give them).
///
/// Why: the library lists the length and width of each file without a full decode.
pub fn info(path: &Path) -> (f64, usize) {
    let Ok(fmt) = open(path) else { return (0.0, 0) };
    let Some(t) = fmt.default_track() else { return (0.0, 0) };
    let p = &t.codec_params;
    let ch = p.channels.map_or(0, |c| c.count());
    match (p.n_frames, p.sample_rate) {
        (Some(n), Some(sr)) if sr > 0 => (n as f64 / sr as f64, ch),
        _ => (0.0, ch),
    }
}

/// Decodes the whole file into planar f32 at `rate`, every channel (at most CHANNELS).
///
/// Why: a loop plays from memory, so that the write loop never waits for the disk; its channels stay apart.
pub fn decode(path: &Path, rate: u32) -> Result<Wide, String> {
    let mut fmt = open(path)?;
    let track = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no audio track")?;
    let id = track.id;
    let mut dec = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut src_rate = track.codec_params.sample_rate.unwrap_or(rate);
    let mut out: Vec<Vec<f32>> = Vec::new();
    let mut buf: Option<SampleBuffer<f32>> = None;
    loop {
        let pkt = match fmt.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        if pkt.track_id() != id {
            continue;
        }
        let audio = match dec.decode(&pkt) {
            Ok(a) => a,
            Err(Error::DecodeError(_)) => continue, // Skip a bad packet.
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let spec = *audio.spec();
        src_rate = spec.rate;
        let ch = spec.channels.count().max(1);
        if out.is_empty() {
            out = vec![Vec::new(); ch.min(CHANNELS)];
        }
        let b = buf.get_or_insert_with(|| SampleBuffer::new(audio.capacity() as u64, spec));
        if b.capacity() < audio.capacity() * ch {
            *b = SampleBuffer::new(audio.capacity() as u64, spec);
        }
        b.copy_interleaved_ref(audio);
        for fr in b.samples().chunks(ch) {
            for (c, o) in out.iter_mut().enumerate() {
                o.push(fr.get(c).copied().unwrap_or(0.0));
            }
        }
    }
    if src_rate != rate {
        out = out.iter().map(|x| resample(x, src_rate, rate)).collect();
    }
    Ok(Wide { data: out })
}

/// Changes the rate of one channel from `from` to `to`, with linear interpolation.
///
/// Why: files at 44.1 kHz and other rates must play at 48 kHz; every channel by the same steps, so they stay aligned.
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    let m = (n as u64 * to as u64 / from.max(1) as u64) as usize;
    let step = from as f64 / to as f64;
    (0..m)
        .map(|k| {
            let t = k as f64 * step;
            let i = (t as usize).min(n - 1);
            let j = (i + 1).min(n - 1);
            let f = (t - i as f64) as f32;
            x[i] * (1.0 - f) + x[j] * f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    /// Writes a 16-bit PCM WAV of `ch` channels at `rate`: channel c holds the value (c + 1) × 1000 on every frame.
    fn wav(path: &std::path::Path, ch: u16, rate: u32, frames: u32) {
        let data = frames * ch as u32 * 2;
        let mut v = Vec::new();
        v.extend(b"RIFF");
        v.extend((36 + data).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(ch.to_le_bytes());
        v.extend(rate.to_le_bytes());
        v.extend((rate * ch as u32 * 2).to_le_bytes());
        v.extend((ch * 2).to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend(data.to_le_bytes());
        for _ in 0..frames {
            for c in 0..ch {
                v.extend(((c as i16 + 1) * 1000).to_le_bytes());
            }
        }
        std::fs::write(path, v).unwrap();
    }

    #[test]
    fn an_8_channel_file_keeps_its_8_channels() {
        let p = std::env::temp_dir().join(format!("wbs-loops-test-{}.wav", std::process::id()));
        wav(&p, 8, 48_000, 4800);
        assert_eq!(super::info(&p), (0.1, 8));
        let w = super::decode(&p, 48_000).unwrap();
        assert_eq!((w.ch(), w.frames()), (8, 4800));
        for c in 0..8 {
            assert!((w.data[c][100] - (c as f32 + 1.0) * 1000.0 / 32768.0).abs() < 1e-6, "channel {}", c + 1);
        }
        // at 44.1 kHz: every channel to the same 48 kHz length
        wav(&p, 6, 44_100, 44_100);
        let w = super::decode(&p, 48_000).unwrap();
        assert_eq!((w.ch(), w.frames()), (6, 48_000));
        let _ = std::fs::remove_file(&p);
    }
}
