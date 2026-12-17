// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Plays two files of different length as one group, from one start sample, without the Tap, a clock or a disk.
//! Run it: `cargo run -p wbs-loops --example use_it`
use std::sync::Arc;
use wbs_loops::multi::{Group, Wide, CHANNELS};

fn main() {
    let mut group = Group::default();
    group.files[0] = Some(Arc::new(Wide { data: vec![vec![0.25; 480]; 6] })); // a 5.1 bed: channels 1-6
    group.files[1] = Some(Arc::new(Wide { data: vec![vec![0.5; 960]; 2] })); // a stereo stem: channels 7-8
    group.play(1_000, true); // start on sample 1000, looped
    let mut block = vec![vec![0.0f64; 480]; CHANNELS];
    group.render(1_240, &mut block); // adds samples 1240 to 1719
    assert_eq!((block[0][0], block[6][0], block[8][0]), (0.25, 0.5, 0.0));
    println!("layout {:?}, position {:?} of {} frames", group.layout(), group.position(1_240), group.longest());
}
