// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The counting voices: sixteen 8 s files, track n saying its number, that PL800 1 and 2 loop until they are given
//! other files.
//!
//! The user (2026-12-17): "I would like some samples just spinning there that are a synthesized voice as wave files
//! saying one on track one, two on two … to 16, so there are 2 players playing these waves in a loop."
//!
//! - samples/count/NN-word.flac, made with ffmpeg's flite voice (slt), 48 kHz mono, 8 s each: track n speaks at second
//!   (n − 1) modulo 8, so the eight lanes of a PL800 count in turn, one a second, and loop without a seam.
//! - They are built into the Tap and written into the loop library (`WBS Count/1-8`, `WBS Count/9-16`) when they are
//!   not there, so that a new install has something to play.
//!
//! Why a separate file: the built-in audio is one job. Used by: store.rs (`seed`, `defaults`).

use std::path::Path;

/// The folder of the counting voices in the library, and its two sets (PL800 1 and 2).
pub(crate) const FOLDER: &str = "WBS Count";
pub(crate) const SETS: [&str; 2] = ["1-8", "9-16"];

/// The sixteen files: their name and their bytes. Why: built into the Tap, they need no install step.
const FILES: [(&str, &[u8]); 16] = [
    ("01-one.flac", include_bytes!("../samples/count/01-one.flac")),
    ("02-two.flac", include_bytes!("../samples/count/02-two.flac")),
    ("03-three.flac", include_bytes!("../samples/count/03-three.flac")),
    ("04-four.flac", include_bytes!("../samples/count/04-four.flac")),
    ("05-five.flac", include_bytes!("../samples/count/05-five.flac")),
    ("06-six.flac", include_bytes!("../samples/count/06-six.flac")),
    ("07-seven.flac", include_bytes!("../samples/count/07-seven.flac")),
    ("08-eight.flac", include_bytes!("../samples/count/08-eight.flac")),
    ("09-nine.flac", include_bytes!("../samples/count/09-nine.flac")),
    ("10-ten.flac", include_bytes!("../samples/count/10-ten.flac")),
    ("11-eleven.flac", include_bytes!("../samples/count/11-eleven.flac")),
    ("12-twelve.flac", include_bytes!("../samples/count/12-twelve.flac")),
    ("13-thirteen.flac", include_bytes!("../samples/count/13-thirteen.flac")),
    ("14-fourteen.flac", include_bytes!("../samples/count/14-fourteen.flac")),
    ("15-fifteen.flac", include_bytes!("../samples/count/15-fifteen.flac")),
    ("16-sixteen.flac", include_bytes!("../samples/count/16-sixteen.flac")),
];

/// Gives the library paths of set `k` (0: 1-8, 1: 9-16), in track order.
pub(crate) fn set_paths(set_index: usize) -> Vec<String> {
    FILES[set_index * 8..set_index * 8 + 8].iter().map(|(name, _)| format!("{FOLDER}/{}/{name}", SETS[set_index])).collect()
}

/// Writes the counting voices into the library `dir` where a file is missing (a file the user changed is kept).
///
/// Why: a new install has something to play; a user who deletes the folder gets it back at the next start.
pub(crate) fn seed(folder: &Path) {
    for (file_index, (name, bytes)) in FILES.iter().enumerate() {
        let set_folder = folder.join(FOLDER).join(SETS[file_index / 8]);
        let path = set_folder.join(name);
        if path.exists() {
            continue;
        }
        if let Err(error) = std::fs::create_dir_all(&set_folder).and_then(|_| std::fs::write(&path, bytes)) {
            wbs_log::warn("loops", &format!("{}: {error}", path.display()));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_voice_is_eight_seconds_and_the_sets_name_them_in_order() {
        let folder = std::env::temp_dir().join(format!("wbs-count-{}", std::process::id()));
        seed(&folder);
        for set_index in 0..2 {
            for (file_index, path) in set_paths(set_index).iter().enumerate() {
                let (seconds, channel_count) = crate::decode::length_and_channels(&folder.join(path));
                assert_eq!(channel_count, 1, "{path}");
                assert!((seconds - 8.0).abs() < 0.01, "{path}: {seconds} s");
                assert!(path.contains(&format!("{:02}-", set_index * 8 + file_index + 1)), "{path}");
            }
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
