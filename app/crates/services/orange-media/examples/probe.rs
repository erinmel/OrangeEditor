//! Checks the native backend on this machine: lists cameras and their modes, reads
//! frames from the first one, and decodes a video file when one is given.
//!
//! `cargo run -p orange-media --example probe -- [--mode 1280x720@30] [video-file]`
//!
//! The first camera opens in `--mode` when given, otherwise in its default mode. The
//! frame rate is counted on the capture thread, so it shows what the camera delivers.
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Parses "1280x720@30" into a size and a frame rate.
fn parse_mode(text: &str) -> Option<((u32, u32), f32)> {
    let (size, fps) = text.split_once('@')?;
    let (width, height) = size.split_once('x')?;
    Some((
        (width.parse().ok()?, height.parse().ok()?),
        fps.parse().ok()?,
    ))
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let wanted = if args.peek().map(String::as_str) == Some("--mode") {
        args.next();
        args.next().as_deref().and_then(parse_mode)
    } else {
        None
    };
    let video = args.next();
    match orange_media::cameras() {
        Err(error) => println!("cameras: {error}"),
        Ok(cameras) => {
            println!("cameras: {}", cameras.len());
            for camera in &cameras {
                println!("  {}", camera.name);
            }
            if let Some(first) = cameras.first() {
                probe_camera(first, wanted);
            }
        }
    }
    if let Some(path) = video {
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

fn probe_camera(info: &orange_media::CameraInfo, wanted: Option<((u32, u32), f32)>) {
    let modes = orange_media::camera_modes(info).unwrap_or_default();
    println!(
        "modes: {} at {} sizes, default {:?}",
        modes.len(),
        orange_media::camera_resolutions(&modes).len(),
        orange_media::default_camera_mode(&modes)
    );
    let mode = wanted.and_then(|(size, fps)| orange_media::closest_camera_mode(&modes, size, fps));
    let delivered = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&delivered);
    let options = orange_media::CameraOptions::NATIVE.with_mode(mode);
    let camera = match orange_media::Camera::open(info, options, move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }) {
        Err(error) => {
            println!("open {}: {error}", info.name);
            return;
        }
        Ok(camera) => camera,
    };
    println!("opened in {:?}", camera.mode());
    // Let exposure settle before counting.
    std::thread::sleep(Duration::from_secs(2));
    let started = Instant::now();
    let before = delivered.load(Ordering::Relaxed);
    let mut size = None;
    while started.elapsed() < Duration::from_secs(4) {
        if let Some(frame) = camera.take_frame() {
            size = Some((frame.width, frame.height));
        }
        if let Some(error) = camera.failure() {
            println!("capture: {error}");
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let seconds = started.elapsed().as_secs_f32();
    let frames = delivered.load(Ordering::Relaxed) - before;
    println!(
        "delivered {:.1} fps over {seconds:.1} s, size {size:?}",
        frames as f32 / seconds
    );
}
