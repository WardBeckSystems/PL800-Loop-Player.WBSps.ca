// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Decodes a loop file into 48 kHz, every channel kept (symphonia: WAV (Waveform Audio File Format), AIFF, FLAC, MP3, AAC (Advanced Audio Coding) / M4A, ALAC, Ogg
//! Vorbis), and reads its length and channels without a decode (for the list of the library).
//!
//! Kept wide: the cart players fold a file to stereo; a loop file's 1 … 16 channels (5.1 crowd beds, 8-track stems)
//! stay apart here. wbs-wave reads the WAVE files that symphonia cannot: RF64 and BW64 (more than 4 gigabytes) and more
//! than 26 channels, as SPROCKETS records them.
//!
//! Why a separate file: the codecs are one job, and only this file uses symphonia. Used by: store.rs, player.rs.

use crate::multi::{Wide, CHANNELS};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// The file extensions that the library lists. Why: the scan skips other files.
pub const EXTENSIONS: [&str; 10] = ["wav", "wave", "aif", "aiff", "flac", "mp3", "m4a", "aac", "ogg", "oga"];

/// Opens a file and probes its container. Why: `seconds` and `decode` both need the format reader.
fn open(path: &Path) -> Result<Box<dyn FormatReader>, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    probe(Box::new(file), path)
}

/// Probes the container of `source`; `path` gives the extension and names the file in an error.
fn probe(source: Box<dyn MediaSource>, path: &Path) -> Result<Box<dyn FormatReader>, String> {
    let media_source = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(&hint, media_source, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(probed.format)
}

/// Gives the length in seconds and the channels from the container (0 when the container does not give them).
///
/// Why: the library lists the length and width of each file without a full decode.
pub fn length_and_channels(path: &Path) -> (f64, usize) {
    if let Ok(Some(wave)) = wbs_wave::open_file(path) {
        return (wave.seconds(), wave.channel_count());
    }
    let Ok(reader) = open(path) else { return (0.0, 0) };
    let Some(track) = reader.default_track() else { return (0.0, 0) };
    let parameters = &track.codec_params;
    let channel_count = parameters.channels.map_or(0, |channels| channels.count());
    match (parameters.n_frames, parameters.sample_rate) {
        (Some(frame_count), Some(file_rate)) if file_rate > 0 => (frame_count as f64 / file_rate as f64, channel_count),
        _ => (0.0, channel_count),
    }
}

/// Decodes the whole file into planar f32 at `rate`, every channel (at most CHANNELS).
///
/// Why: a loop plays from memory, so that the write loop never waits for the disk; its channels stay apart.
pub fn decode(path: &Path, rate: u32) -> Result<Wide, String> {
    match wbs_wave::open_file(path)? {
        Some(wave) => decode_wave(wave, path, rate),
        None => decode_reader(open(path)?, path, rate),
    }
}

/// Reads all the audio of a WAVE file that symphonia cannot read.
fn decode_wave<Source: Read>(mut wave: wbs_wave::Wave<Source>, path: &Path, rate: u32) -> Result<Wide, String> {
    let (channel_count, file_rate) = (wave.channel_count(), wave.sample_rate());
    check_rate(file_rate, path)?;
    let mut out: Vec<Vec<f32>> = vec![Vec::new(); channel_count.min(CHANNELS)];
    loop {
        let samples = wave.read().map_err(|error| format!("{}: {error}", path.display()))?;
        if samples.is_empty() {
            return Ok(at_rate(out, file_rate, rate));
        }
        add_channels(&mut out, samples, channel_count);
    }
}

/// Adds `samples`, `channel_count` channels beside each other, to the channels of `out`.
fn add_channels(out: &mut [Vec<f32>], samples: &[f32], channel_count: usize) {
    for frame in samples.chunks(channel_count) {
        for (channel_index, channel) in out.iter_mut().enumerate() {
            channel.push(frame.get(channel_index).copied().unwrap_or(0.0));
        }
    }
}

/// Gives the channels at `rate`.
fn at_rate(channels: Vec<Vec<f32>>, file_rate: u32, rate: u32) -> Wide {
    let data = if file_rate == rate { channels } else { channels.iter().map(|channel| resample(channel, file_rate, rate)).collect() };
    Wide { data }
}

/// Decodes a file that is in memory (a sample track), as `decode` does.
pub fn decode_bytes(file: Arc<Vec<u8>>, path: &Path, rate: u32) -> Result<Wide, String> {
    decode_reader(probe(Box::new(Cursor::new(Shared(file))), path)?, path, rate)
}

/// The bytes of a shared file, for a Cursor. Why: a decode reads the one copy in memory.
struct Shared(Arc<Vec<u8>>);
impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Reads all the audio of `reader`.
fn decode_reader(mut reader: Box<dyn FormatReader>, path: &Path, rate: u32) -> Result<Wide, String> {
    let track = reader.tracks().iter().find(|candidate| candidate.codec_params.codec != CODEC_TYPE_NULL).ok_or("no audio track")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut file_rate = track.codec_params.sample_rate.unwrap_or(rate);
    let mut out: Vec<Vec<f32>> = Vec::new();
    let mut sample_buffer: Option<SampleBuffer<f32>> = None;
    loop {
        let packet = match reader.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Error::DecodeError(_)) => continue, // Skip a bad packet.
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        let specification = *audio.spec();
        file_rate = specification.rate;
        let channel_count = specification.channels.count().max(1);
        if out.is_empty() {
            out = vec![Vec::new(); channel_count.min(CHANNELS)];
        }
        let buffer = sample_buffer.get_or_insert_with(|| SampleBuffer::new(audio.capacity() as u64, specification));
        if buffer.capacity() < audio.capacity() * channel_count {
            *buffer = SampleBuffer::new(audio.capacity() as u64, specification);
        }
        buffer.copy_interleaved_ref(audio);
        add_channels(&mut out, buffer.samples(), channel_count);
    }
    check_rate(file_rate, path)?;
    Ok(at_rate(out, file_rate, rate))
}

/// The sample rates of a file that is played, in hertz.
///
/// Why: a file is made longer by the ratio of the rates, in memory. a header that says 1 hertz makes a file of some megabytes
/// 48000 times as long, and that ends the whole Tap.
const RATES: std::ops::RangeInclusive<u32> = 4_000..=768_000;

/// Gives an error for a file whose sample rate is not played. Why: see `RATES`.
fn check_rate(file_rate: u32, path: &Path) -> Result<(), String> {
    if RATES.contains(&file_rate) { Ok(()) } else { Err(format!("{}: a sample rate of {file_rate} Hz is not played", path.display())) }
}

/// Changes the rate of one channel from `from` to `to`, with linear interpolation.
///
/// Why: files at 44.1 kHz and other rates must play at 48 kHz; every channel by the same steps, so they stay aligned.
fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    let sample_count = samples.len();
    if sample_count == 0 {
        return Vec::new();
    }
    let output_count = (sample_count as u64 * to as u64 / from.max(1) as u64) as usize;
    let step = from as f64 / to as f64;
    (0..output_count)
        .map(|output_index| {
            let source_position = output_index as f64 * step;
            let before = (source_position as usize).min(sample_count - 1);
            let after = (before + 1).min(sample_count - 1);
            let fraction = (source_position - before as f64) as f32;
            samples[before] * (1.0 - fraction) + samples[after] * fraction
        })
        .collect()
}

#[cfg(test)]
mod tests {
    /// A file that says it has a rate no audio has is refused before it is made longer.
    #[test]
    fn a_file_with_no_real_rate_is_refused() {
        let wav = |form: &[u8; 4], rate: u32| {
            let (samples, mut bytes) = ([0u8; 9_600], Vec::new());
            for part in [&form[..], &(36 + samples.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(), &(rate.saturating_mul(2)).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(samples.len() as u32).to_le_bytes(), &samples] {
                bytes.extend_from_slice(part);
            }
            let path = std::env::temp_dir().join(format!("wbs-decode-rate-loops-{}-{rate}.wav", std::process::id()));
            std::fs::write(&path, bytes).unwrap();
            let decoded = super::decode(&path, 48_000);
            let _ = std::fs::remove_file(&path);
            decoded
        };
        // RF64 is the form of a long recording, which another reader reads.
        for form in [b"RIFF", b"RF64"] {
            assert!(wav(form, 44_100).is_ok());
            for rate in [1, 100, 3_999] {
                assert!(wav(form, rate).is_err_and(|error| error.contains("sample rate")), "{rate}");
            }
        }
    }

    /// Writes a 16-bit PCM (Pulse-Code Modulation) WAV of `ch` channels at `rate`: channel c holds the value (c + 1) × 1000 on every frame.
    fn wav(path: &std::path::Path, channel_count: u16, rate: u32, frames: u32) {
        let data_bytes = frames * channel_count as u32 * 2;
        let mut file_bytes = Vec::new();
        file_bytes.extend(b"RIFF");
        file_bytes.extend((36 + data_bytes).to_le_bytes());
        file_bytes.extend(b"WAVEfmt ");
        file_bytes.extend(16u32.to_le_bytes());
        file_bytes.extend(1u16.to_le_bytes());
        file_bytes.extend(channel_count.to_le_bytes());
        file_bytes.extend(rate.to_le_bytes());
        file_bytes.extend((rate * channel_count as u32 * 2).to_le_bytes());
        file_bytes.extend((channel_count * 2).to_le_bytes());
        file_bytes.extend(16u16.to_le_bytes());
        file_bytes.extend(b"data");
        file_bytes.extend(data_bytes.to_le_bytes());
        for _ in 0..frames {
            for channel in 0..channel_count {
                file_bytes.extend(((channel as i16 + 1) * 1000).to_le_bytes());
            }
        }
        std::fs::write(path, file_bytes).unwrap();
    }

    #[test]
    fn an_8_channel_file_keeps_its_8_channels() {
        let path = std::env::temp_dir().join(format!("wbs-loops-test-{}.wav", std::process::id()));
        wav(&path, 8, 48_000, 4800);
        assert_eq!(super::length_and_channels(&path), (0.1, 8));
        let wide = super::decode(&path, 48_000).unwrap();
        assert_eq!((wide.channel_count(), wide.frames()), (8, 4800));
        for channel in 0..8 {
            assert!((wide.data[channel][100] - (channel as f32 + 1.0) * 1000.0 / 32768.0).abs() < 1e-6, "channel {}", channel + 1);
        }
        // at 44.1 kHz: every channel to the same 48 kHz length
        wav(&path, 6, 44_100, 44_100);
        let wide = super::decode(&path, 48_000).unwrap();
        assert_eq!((wide.channel_count(), wide.frames()), (6, 48_000));
        let _ = std::fs::remove_file(&path);
    }

    /// Why: SPROCKETS makes an RF64 file of a recording above 4 gigabytes, and records up to 64 tracks.
    #[test]
    fn an_rf64_file_of_32_channels_keeps_the_first_16() {
        let path = std::env::temp_dir().join(format!("wbs-loops-long-{}.wav", std::process::id()));
        wav(&path, 32, 48_000, 4800);
        let short = std::fs::read(&path).unwrap();
        let size = short.len() as u64 - 44;
        let mut long = b"RF64\xff\xff\xff\xffWAVEds64\x1c\0\0\0".to_vec();
        [size + 72, size, 4800].iter().for_each(|number| long.extend(number.to_le_bytes()));
        long.extend([0u8; 4]);
        long.extend(&short[12..40]);
        long.extend([0xff; 4]);
        long.extend(&short[44..]);
        std::fs::write(&path, long).unwrap();
        assert_eq!(super::length_and_channels(&path), (0.1, 32));
        let wide = super::decode(&path, 48_000).unwrap();
        assert_eq!((wide.channel_count(), wide.frames()), (16, 4800));
        assert_eq!(wide.data[15][4799], 16_000.0 / 32_768.0);
        let _ = std::fs::remove_file(&path);
    }
}
