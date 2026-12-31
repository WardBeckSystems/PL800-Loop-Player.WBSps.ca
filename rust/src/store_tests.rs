// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The tests of the rows that follow their files (WardBeckSystems/WBSps.ca-Site-building-tools#149).

use super::*;
use crate::player::lay;

const TAKE: &str = "019b7212-0000-7000-8000-000000000001";

/// Makes a WAVE file with half a second of silence.
fn wave(uuid: Option<&str>) -> Vec<u8> {
    let ixml = uuid.map_or(String::new(), |uuid| format!("<BWFXML><FILE_UID>{uuid}</FILE_UID></BWFXML>"));
    let ixml = format!("{ixml}{}", " ".repeat(ixml.len() % 2));
    let audio = vec![0u8; 48_000];
    let format = [&1u16.to_le_bytes()[..], &1u16.to_le_bytes(), &48_000u32.to_le_bytes(), &96_000u32.to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes()].concat();
    let chunks: Vec<u8> = [(b"fmt ", &format[..]), (b"iXML", ixml.as_bytes()), (b"data", &audio)].iter().flat_map(|(name, content)| [&name[..], &(content.len() as u32).to_le_bytes(), content].concat()).collect();
    [&b"RIFF"[..], &(chunks.len() as u32 + 4).to_le_bytes(), b"WAVE", &chunks].concat()
}

/// An old list, a moved file, a file that is away and another file at its place.
#[test]
fn a_row_follows_its_file_and_an_old_list_loads() {
    let root = std::env::temp_dir().join(format!("wbs-loops-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (folder, path) = (root.join("loops"), root.join("loops.json"));
    std::fs::create_dir_all(folder.join("Stems")).unwrap();
    std::fs::write(folder.join("bed.wav"), wave(Some(TAKE))).unwrap();
    std::fs::write(folder.join("plain.wav"), wave(None)).unwrap();
    let old = json!({"modules": [{"loop": true, "tracks": ["plain.wav"]}, {"loop": true, "tracks": ["plain.wav"]}, {"loop": false, "tracks": ["", "bed.wav", "plain.wav"]}]});
    std::fs::write(&path, old.to_string()).unwrap();
    let load = || load_from(folder.clone(), &path);
    let row = |state_now: &State| state_now.players[2].rows[1].track.clone();
    let state_now = load();
    assert_eq!((row(&state_now).as_str(), state_now.players[2].rows[2].track.as_str(), state_now.players[2].looped), ("bed.wav", "plain.wav", false));
    let address = json!({"track": "bed.wav", "address": format!("urn:uuid:{TAKE}")});
    let mut expected = old.clone();
    expected["modules"][2]["assets"] = json!([null, address, null]);
    assert_eq!(serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap()).unwrap(), expected, "only the addresses are new");
    std::fs::rename(folder.join("bed.wav"), folder.join("Stems/bed 2.wav")).unwrap();
    let state_now = load();
    assert_eq!(row(&state_now), "Stems/bed 2.wav");
    let saved: Value = serde_json::from_str(&text_of(&state_now)).unwrap();
    assert_eq!(saved["modules"][2]["tracks"][1], "Stems/bed 2.wav", "as an older Tap reads it");
    // The file is away, and another one has its old name.
    std::fs::remove_file(folder.join("Stems/bed 2.wav")).unwrap();
    std::fs::write(folder.join("bed.wav"), wave(None)).unwrap();
    let mut state_now = load();
    lay(&mut state_now);
    assert!(state_now.players[2].rows[1].error.contains("another one: pick it again"), "{}", state_now.players[2].rows[1].error);
    let saved: Value = serde_json::from_str(&text_of(&state_now)).unwrap();
    assert_eq!((&saved["modules"][2]["tracks"][1], &saved["modules"][2]["assets"][1]), (&json!("bed.wav"), &address));
    let _ = std::fs::remove_dir_all(&root);
}
