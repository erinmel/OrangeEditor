//! Checks the native backend on this machine: lists cameras, reads frames from the
//! first one, and decodes a video file when one is given.
//!
//! `cargo run -p orange-media --example probe -- [video-file]`
use std::time::{Duration, Instant};

fn main() {
    match orange_media::cameras() {
        Err(error) => println!("cameras: {error}"),
        Ok(cameras) => {
            println!("cameras: {}", cameras.len());
            for camera in &cameras {
                println!("  {}", camera.name);
            }
            if let Some(first) = cameras.first() {
                match orange_media::Camera::open(
                    first,
                    orange_media::CameraOptions::default(),
                    || {},
                ) {
                    Err(error) => println!("open {}: {error}", first.name),
                    Ok(camera) => {
                        let started = Instant::now();
                        let mut frames = 0;
                        let mut size = None;
                        while started.elapsed() < Duration::from_secs(3) {
                            if let Some(frame) = camera.take_frame() {
                                frames += 1;
                                size = Some((frame.width, frame.height));
                            }
                            if let Some(error) = camera.failure() {
                                println!("capture: {error}");
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(10));
                        }
                        println!("captured {frames} frames in 3 s, size {size:?}");
                    }
                }
            }
        }
    }
    if let Some(path) = std::env::args_os().nth(1) {
        let options = orange_media::DecodeOptions {
            max_seconds: 30.0,
            fps: 12.0,
            width: 256,
            height: 144,
            audio_rate: 16_000,
        };
        let started = Instant::now();
        match orange_media::decode(std::path::Path::new(&path), options) {
            Ok(clip) => println!(
                "decoded {} frames ({:.1} s) and {} audio samples in {:?}",
                clip.frame_count(),
                clip.seconds(),
                clip.audio.len(),
                started.elapsed()
            ),
            Err(error) => println!("decode: {error}"),
        }
    }
}
