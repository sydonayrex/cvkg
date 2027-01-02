use image::{ImageFormat, RgbaImage};
use std::io::Cursor;

/// A single captured frame, RGBA8, tightly packed.
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Encode one frame as a PNG byte buffer.
pub fn encode_png(frame: &CapturedFrame) -> Result<Vec<u8>, String> {
    let img = RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())
        .ok_or("frame buffer size does not match width*height*4")?;
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

/// Encode a sequence of frames as an animated GIF.
///
/// Validates that all frames share uniform non-zero dimensions fitting in `u16`,
/// that each frame's RGBA buffer length equals `width * height * 4`, and clamps
/// the per-frame delay to at least 1 centisecond (10ms).
pub fn encode_gif(frames: &[CapturedFrame], fps: u16) -> Result<Vec<u8>, String> {
    let first = frames.first().ok_or("no frames to encode")?;
    if first.width == 0 || first.height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    let w = u16::try_from(first.width)
        .map_err(|_| format!("frame width {} exceeds GIF u16::MAX", first.width))?;
    let h = u16::try_from(first.height)
        .map_err(|_| format!("frame height {} exceeds GIF u16::MAX", first.height))?;
    let expected_len = (first.width as usize)
        .checked_mul(first.height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or("frame dimensions overflow buffer size")?;

    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, w, h, &[]).map_err(|e| e.to_string())?;
        let delay_cs = (100 / fps.max(1)).max(1);
        for (idx, frame) in frames.iter().enumerate() {
            if frame.width != first.width || frame.height != first.height {
                return Err(format!(
                    "frame {idx} dimensions {}x{} do not match first frame {}x{}",
                    frame.width, frame.height, first.width, first.height
                ));
            }
            if frame.rgba.len() != expected_len {
                return Err(format!(
                    "frame {idx} buffer length {} does not match expected {expected_len}",
                    frame.rgba.len()
                ));
            }
            let mut rgba = frame.rgba.clone();
            let mut gif_frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 10);
            gif_frame.delay = delay_cs;
            encoder.write_frame(&gif_frame).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn captured_frame_constructs() {
        let frame = CapturedFrame {
            width: 100,
            height: 100,
            rgba: vec![0u8; 100 * 100 * 4],
        };
        assert_eq!(frame.width, 100);
        assert_eq!(frame.height, 100);
        assert_eq!(frame.rgba.len(), 40_000);
    }

    #[test]
    fn encode_png_produces_valid_output() {
        let frame = CapturedFrame {
            width: 10,
            height: 10,
            rgba: vec![255u8; 10 * 10 * 4],
        };
        let result = encode_png(&frame);
        assert!(result.is_ok());
        let png_bytes = result.unwrap();
        // PNG magic bytes: 0x89 0x50 0x4E 0x47
        assert_eq!(&png_bytes[..4], &[0x89, 0x50, 0x4E, 0x47]);
    }

    #[test]
    fn encode_gif_produces_valid_output() {
        let frame = CapturedFrame {
            width: 10,
            height: 10,
            rgba: vec![255u8; 10 * 10 * 4],
        };
        let result = encode_gif(&[frame], 30);
        assert!(result.is_ok());
        let gif_bytes = result.unwrap();
        // GIF magic bytes: "GIF89a" or "GIF87a"
        assert_eq!(&gif_bytes[..3], b"GIF");
    }

    #[test]
    fn encode_gif_rejects_oversized_dimensions() {
        let frame = CapturedFrame {
            width: u16::MAX as u32 + 1,
            height: 1,
            rgba: Vec::new(),
        };
        assert!(encode_gif(&[frame], 30).is_err());
    }

    #[test]
    fn encode_gif_rejects_mismatched_frame_dimensions() {
        let f1 = CapturedFrame {
            width: 4,
            height: 4,
            rgba: vec![0u8; 4 * 4 * 4],
        };
        let f2 = CapturedFrame {
            width: 8,
            height: 4,
            rgba: vec![0u8; 8 * 4 * 4],
        };
        assert!(encode_gif(&[f1, f2], 30).is_err());
    }

    #[test]
    fn encode_gif_rejects_short_rgba_buffer() {
        let frame = CapturedFrame {
            width: 4,
            height: 4,
            rgba: vec![0u8; 10],
        };
        assert!(encode_gif(&[frame], 30).is_err());
    }

    #[test]
    fn encode_gif_clamps_delay_for_high_fps() {
        let frame = CapturedFrame {
            width: 4,
            height: 4,
            rgba: vec![255u8; 4 * 4 * 4],
        };
        let gif_bytes = encode_gif(&[frame], 240).expect("high fps should clamp delay_cs >= 1");
        assert_eq!(&gif_bytes[..3], b"GIF");
    }
}
