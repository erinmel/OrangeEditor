//! Animated images through the Windows Imaging Component, which ships a GIF decoder.
//! Frames are composed onto the logical screen with each frame's offset and disposal,
//! then sampled at the clip's frame rate like a video.
#![allow(unsafe_code)]

use std::path::Path;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
    IWICMetadataQueryReader, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows_core::{HSTRING, PCWSTR, w};

use crate::convert::fit_into;
use crate::media_foundation::on_worker;
use crate::{DecodeOptions, Frame, MediaError};

fn system(operation: &'static str) -> impl FnOnce(windows_core::Error) -> MediaError {
    move |error| MediaError::System {
        operation,
        detail: error.message(),
    }
}

/// A metadata number such as a frame offset or delay, if the image has it.
fn number(reader: Option<&IWICMetadataQueryReader>, name: PCWSTR) -> Option<u16> {
    let mut value = PROPVARIANT::default();
    // SAFETY: `name` is a static wide string and `value` a live local that the call fills.
    unsafe { reader?.GetMetadataByName(name, &mut value) }.ok()?;
    u16::try_from(&value).ok()
}

/// One composed frame and how long it shows, in seconds.
struct Shown {
    frame: Frame,
    seconds: f64,
}

/// GIF frames that show for 0 or 10 ms play at 100 ms, as browsers do.
fn frame_seconds(delay_centiseconds: Option<u16>) -> f64 {
    match delay_centiseconds {
        Some(delay) if delay > 1 => f64::from(delay) / 100.0,
        _ => 0.1,
    }
}

/// Draws `pixels` (RGBA, `width` wide) onto `canvas` at `left`, `top`, skipping
/// transparent pixels as GIF compositing does.
fn draw(
    canvas: &mut [u8],
    screen: (usize, usize),
    pixels: &[u8],
    size: (usize, usize),
    at: (usize, usize),
) {
    for y in 0..size.1 {
        let row = at.1 + y;
        if row >= screen.1 {
            break;
        }
        for x in 0..size.0 {
            let column = at.0 + x;
            if column >= screen.0 {
                break;
            }
            let from = (y * size.0 + x) * 4;
            if pixels[from + 3] == 0 {
                continue;
            }
            let to = (row * screen.0 + column) * 4;
            canvas[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
        }
    }
}

/// The canvas over black, so transparent areas show as the player's background.
fn opaque(canvas: &[u8], screen: (usize, usize)) -> Frame {
    let mut rgba = canvas.to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
        pixel[3] = 255;
    }
    Frame {
        width: screen.0,
        height: screen.1,
        rgba,
    }
}

fn compose(path: &HSTRING, options: DecodeOptions) -> Result<Vec<Shown>, MediaError> {
    // SAFETY: COM is initialized on this worker thread; the class ID is a static constant.
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(system("Starting the image decoder"))?;
    // SAFETY: the path outlives the call; no vendor is preferred.
    let decoder = unsafe {
        factory.CreateDecoderFromFilename(path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
    }
    .map_err(|_| MediaError::NoVideo)?;
    // SAFETY: the decoder is a live object of this thread.
    let count = unsafe { decoder.GetFrameCount() }.map_err(system("Reading the image"))?;
    // SAFETY: as above; an image without container metadata returns an error.
    let container = unsafe { decoder.GetMetadataQueryReader() }.ok();
    let first = (
        number(container.as_ref(), w!("/logscrdesc/Width")),
        number(container.as_ref(), w!("/logscrdesc/Height")),
    );
    let mut screen = (
        usize::from(first.0.unwrap_or(0)),
        usize::from(first.1.unwrap_or(0)),
    );
    let mut canvas = Vec::new();
    let mut shown = Vec::with_capacity(count as usize);
    let mut total = 0.0;
    for index in 0..count {
        // SAFETY: `index` is below the frame count.
        let frame = unsafe { decoder.GetFrame(index) }.map_err(system("Reading the image"))?;
        let (mut width, mut height) = (0_u32, 0_u32);
        // SAFETY: the out pointers refer to live locals.
        unsafe { frame.GetSize(&mut width, &mut height) }.map_err(system("Reading the image"))?;
        let size = (width as usize, height as usize);
        if screen.0 == 0 || screen.1 == 0 {
            screen = size;
        }
        if canvas.is_empty() {
            canvas = vec![0; screen.0 * screen.1 * 4];
        }
        // SAFETY: the frame is live; a frame without metadata reads as offset zero.
        let metadata = unsafe { frame.GetMetadataQueryReader() }.ok();
        let at = (
            usize::from(number(metadata.as_ref(), w!("/imgdesc/Left")).unwrap_or(0)),
            usize::from(number(metadata.as_ref(), w!("/imgdesc/Top")).unwrap_or(0)),
        );
        let seconds = frame_seconds(number(metadata.as_ref(), w!("/grctlext/Delay")));
        let disposal = number(metadata.as_ref(), w!("/grctlext/Disposal")).unwrap_or(0);
        // SAFETY: the frame is a live bitmap source; the format GUID is a static constant.
        let rgba = unsafe { WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &frame) }
            .map_err(system("Converting the image"))?;
        let mut pixels = vec![0; size.0 * size.1 * 4];
        // SAFETY: a null rectangle copies the whole frame; the buffer holds exactly
        // `height` rows of `width * 4` bytes.
        unsafe { rgba.CopyPixels(std::ptr::null(), width * 4, &mut pixels) }
            .map_err(system("Converting the image"))?;
        let previous = (disposal == 3).then(|| canvas.clone());
        draw(&mut canvas, screen, &pixels, size, at);
        shown.push(Shown {
            frame: fit_into(
                &opaque(&canvas, screen),
                options.width,
                options.height,
                true,
            ),
            seconds,
        });
        match (disposal, previous) {
            (2, _) => {
                for y in at.1..(at.1 + size.1).min(screen.1) {
                    let start = (y * screen.0 + at.0.min(screen.0)) * 4;
                    let end = (y * screen.0 + (at.0 + size.0).min(screen.0)) * 4;
                    canvas[start..end].fill(0);
                }
            }
            (3, Some(previous)) => canvas = previous,
            _ => {}
        }
        total += seconds;
        if total >= f64::from(options.max_seconds) {
            break;
        }
    }
    if shown.is_empty() {
        return Err(MediaError::NoVideo);
    }
    Ok(shown)
}

/// Samples composed frames at the clip's frame rate, as concatenated RGBA frames.
fn sample(shown: &[Shown], options: DecodeOptions) -> Vec<u8> {
    let total: f64 = shown.iter().map(|frame| frame.seconds).sum();
    let length = total.min(f64::from(options.max_seconds));
    let fps = f64::from(options.fps.max(1.0));
    // Rounded, not ceiled: 0.3 s at 10 fps is 3.0000000004 in floating point.
    let count = ((length * fps).round() as usize).max(1);
    let mut frames = Vec::with_capacity(count * options.width * options.height * 4);
    let (mut current, mut ends) = (0, shown[0].seconds);
    for target in 0..count {
        let time = target as f64 / fps;
        while time >= ends && current + 1 < shown.len() {
            current += 1;
            ends += shown[current].seconds;
        }
        frames.extend_from_slice(&shown[current].frame.rgba);
    }
    frames
}

/// Decodes an animated image into frames at the clip's rate. It has no audio.
pub(crate) fn decode(path: &Path, options: DecodeOptions) -> Result<Vec<u8>, MediaError> {
    let path = HSTRING::from(path.as_os_str());
    on_worker(move || compose(&path, options).map(|shown| sample(&shown, options)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> DecodeOptions {
        DecodeOptions {
            max_seconds: 30.0,
            fps: 10.0,
            width: 1,
            height: 1,
            audio_rate: 16_000,
        }
    }

    fn solid(value: u8) -> Frame {
        Frame {
            width: 1,
            height: 1,
            rgba: vec![value, value, value, 255],
        }
    }

    #[test]
    fn frames_hold_for_their_delay_at_the_clip_rate() {
        let shown = [
            Shown {
                frame: solid(1),
                seconds: 0.2,
            },
            Shown {
                frame: solid(2),
                seconds: 0.1,
            },
        ];
        let frames = sample(&shown, options());
        let values: Vec<u8> = frames
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[0])
            .collect();
        assert_eq!(values, [1, 1, 2]);
    }

    /// A 2×2 animated GIF: `frames` of (palette index, delay in centiseconds). The
    /// palette is red, blue, black, white. Each LZW stream clears before the code
    /// table would widen, so every code stays three bits.
    fn gif(frames: &[(u8, u16)]) -> Vec<u8> {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend_from_slice(&[2, 0, 2, 0, 0b1000_0001, 0, 0]);
        bytes.extend_from_slice(&[255, 0, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255]);
        for &(color, delay) in frames {
            let [low, high] = delay.to_le_bytes();
            bytes.extend_from_slice(&[0x21, 0xF9, 4, 0, low, high, 0, 0]);
            bytes.extend_from_slice(&[0x2C, 0, 0, 0, 0, 2, 0, 2, 0, 0]);
            let codes = [4, color, color, 4, color, color, 5];
            let mut packed = [0_u8; 3];
            for (index, code) in codes.iter().enumerate() {
                for bit in 0..3 {
                    if code >> bit & 1 == 1 {
                        let at = index * 3 + bit;
                        packed[at / 8] |= 1 << (at % 8);
                    }
                }
            }
            bytes.extend_from_slice(&[2, 3]);
            bytes.extend_from_slice(&packed);
            bytes.push(0);
        }
        bytes.push(0x3B);
        bytes
    }

    #[test]
    fn the_system_decoder_plays_an_animated_gif_at_the_clip_rate() {
        let path = std::env::temp_dir().join(format!("orange-media-{}.gif", std::process::id()));
        std::fs::write(&path, gif(&[(0, 20), (1, 10)])).expect("write test gif");
        let options = DecodeOptions {
            width: 2,
            height: 2,
            ..options()
        };
        let decoded = decode(&path, options);
        let _ = std::fs::remove_file(&path);
        let frames = decoded.expect("decode gif");
        let first_pixels: Vec<[u8; 4]> = frames
            .as_chunks::<16>()
            .0
            .iter()
            .map(|frame| [frame[0], frame[1], frame[2], frame[3]])
            .collect();
        assert_eq!(
            first_pixels,
            [[255, 0, 0, 255], [255, 0, 0, 255], [0, 0, 255, 255]]
        );
    }

    #[test]
    fn short_delays_play_at_a_tenth_of_a_second() {
        assert_eq!(frame_seconds(None), 0.1);
        assert_eq!(frame_seconds(Some(1)), 0.1);
        assert_eq!(frame_seconds(Some(5)), 0.05);
    }

    #[test]
    fn composition_skips_transparent_pixels_and_clips_to_the_screen() {
        let mut canvas = vec![9; 2 * 2 * 4];
        let pixels = [1, 1, 1, 255, 0, 0, 0, 0];
        draw(&mut canvas, (2, 2), &pixels, (2, 1), (1, 1));
        assert_eq!(&canvas[12..16], [1, 1, 1, 255]);
        assert_eq!(&canvas[8..12], [9, 9, 9, 9]);
        let frame = opaque(&[255, 255, 255, 0], (1, 1));
        assert_eq!(frame.rgba, [0, 0, 0, 255]);
    }
}
