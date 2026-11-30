//! Pixel and sample conversions shared by the platform backends.
use crate::Frame;

/// Scales `frame` to fit inside `width` × `height`, keeping its aspect ratio, and
/// centres it on black. A frame that already fits is centred without scaling only when
/// `letterbox` is set; otherwise it is returned unchanged.
pub fn fit_into(frame: &Frame, width: usize, height: usize, letterbox: bool) -> Frame {
    if frame.width == 0 || frame.height == 0 || width == 0 || height == 0 {
        return Frame {
            width,
            height,
            rgba: black(width, height),
        };
    }
    let scale = (width as f32 / frame.width as f32).min(height as f32 / frame.height as f32);
    let scale = if letterbox { scale } else { scale.min(1.0) };
    let inner_width = ((frame.width as f32 * scale).round() as usize).clamp(1, width);
    let inner_height = ((frame.height as f32 * scale).round() as usize).clamp(1, height);
    let (out_width, out_height) = if letterbox {
        (width, height)
    } else {
        (inner_width, inner_height)
    };
    if !letterbox && inner_width == frame.width && inner_height == frame.height {
        return frame.clone();
    }
    let mut rgba = black(out_width, out_height);
    let left = (out_width - inner_width) / 2;
    let top = (out_height - inner_height) / 2;
    for y in 0..inner_height {
        let source_y = y * frame.height / inner_height;
        for x in 0..inner_width {
            let source_x = x * frame.width / inner_width;
            let from = (source_y * frame.width + source_x) * 4;
            let to = ((top + y) * out_width + left + x) * 4;
            rgba[to..to + 4].copy_from_slice(&frame.rgba[from..from + 4]);
        }
    }
    Frame {
        width: out_width,
        height: out_height,
        rgba,
    }
}

fn black(width: usize, height: usize) -> Vec<u8> {
    [0, 0, 0, 255].repeat(width * height)
}

/// Converts 32-bit BGRX rows, whose first row starts at `top` and advances by `stride`
/// bytes (negative for bottom-up images), to an opaque RGBA frame.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "Media Foundation delivers BGRX")
)]
pub(crate) fn bgrx_to_rgba(
    bytes: &[u8],
    width: usize,
    height: usize,
    top: usize,
    stride: isize,
) -> Option<Frame> {
    let row_bytes = width.checked_mul(4)?;
    let frame_bytes = row_bytes.checked_mul(height)?;
    if frame_bytes > bytes.len() || row_bytes > stride.unsigned_abs() {
        return None;
    }
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(frame_bytes).ok()?;
    for row in 0..height {
        let start = top.checked_add_signed(stride.checked_mul(row as isize)?)?;
        let line = bytes.get(start..start.checked_add(row_bytes)?)?;
        for [blue, green, red, _] in line.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[*red, *green, *blue, 255]);
        }
    }
    Some(Frame {
        width,
        height,
        rgba,
    })
}

/// Mixes interleaved `channels` down to mono and resamples linearly from `from` to `to`
/// samples per second. Non-finite samples become silence.
pub fn mono_resampled(interleaved: &[f32], channels: usize, from: u32, to: u32) -> Vec<f32> {
    let channels = channels.max(1);
    let mono: Vec<f32> = interleaved
        .chunks_exact(channels)
        .map(|frame| {
            let sum: f32 = frame
                .iter()
                .map(|sample| if sample.is_finite() { *sample } else { 0.0 })
                .sum();
            (sum / channels as f32).clamp(-1.0, 1.0)
        })
        .collect();
    if from == to || from == 0 || to == 0 || mono.len() < 2 {
        return mono;
    }
    let step = f64::from(from) / f64::from(to);
    let count = ((mono.len() - 1) as f64 / step).floor() as usize + 1;
    (0..count)
        .map(|index| {
            let at = index as f64 * step;
            let low = at.floor() as usize;
            let high = (low + 1).min(mono.len() - 1);
            let blend = (at - low as f64) as f32;
            mono[low] + (mono[high] - mono[low]) * blend
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: usize, height: usize, rgba: [u8; 4]) -> Frame {
        Frame {
            width,
            height,
            rgba: rgba.repeat(width * height),
        }
    }

    #[test]
    fn letterboxing_centres_a_wide_frame_on_black() {
        let fitted = fit_into(&solid(4, 1, [9, 9, 9, 255]), 4, 4, true);
        assert_eq!((fitted.width, fitted.height), (4, 4));
        let pixel = |x: usize, y: usize| &fitted.rgba[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        assert_eq!(pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(0, 1), [9, 9, 9, 255]);
    }

    #[test]
    fn fitting_only_shrinks_large_frames() {
        let small = solid(2, 2, [1, 2, 3, 255]);
        assert_eq!(fit_into(&small, 640, 360, false), small);
        let large = fit_into(&solid(1920, 1080, [1, 2, 3, 255]), 640, 360, false);
        assert_eq!((large.width, large.height), (640, 360));
    }

    #[test]
    fn bgrx_rows_convert_top_down_and_bottom_up() {
        // Two rows of one pixel: blue, then red, with an unused fourth byte.
        let bytes = [255, 0, 0, 0, 0, 0, 255, 0];
        let down = bgrx_to_rgba(&bytes, 1, 2, 0, 4).unwrap();
        assert_eq!(down.rgba, [0, 0, 255, 255, 255, 0, 0, 255]);
        let up = bgrx_to_rgba(&bytes, 1, 2, 4, -4).unwrap();
        assert_eq!(up.rgba, [255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(bgrx_to_rgba(&bytes, 1, 3, 0, 4).is_none());
    }

    #[test]
    fn audio_downmixes_and_resamples() {
        let stereo = [1.0, 0.0, 0.0, 1.0, f32::NAN, 0.5];
        assert_eq!(mono_resampled(&stereo, 2, 8, 8), [0.5, 0.5, 0.25]);
        let tone: Vec<f32> = (0..48).map(|i| i as f32 / 48.0).collect();
        let down = mono_resampled(&tone, 1, 48_000, 16_000);
        assert_eq!(down.len(), 16);
        assert!((down[1] - 3.0 / 48.0).abs() < 1e-6);
    }
}
