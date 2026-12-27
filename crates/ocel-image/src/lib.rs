// SPDX-License-Identifier: MIT
//! Pure Safe-Rust `#![no_std]` image decoder for BMP, PNG, JPEG, WebP, and
//! (under the `svg` / `desktop` feature) flat-path SVG rasterization.
//!
//! Decoded pixels are packed in BGRA8888 order inside [`DecodedImage`] to match
//! `ocel-readability` and `lipos-html`.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

extern crate alloc;

pub mod bmp;
#[cfg(feature = "svg")]
pub mod svg;

pub use bmp::{decode_bmp, decode_bmp_with_max_pixels};
pub use ocel_readability::DecodedImage;

use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};

/// Default pixel budget for embedded profile (1 MiP).
pub const DEFAULT_EMBEDDED_MAX_PIXELS: usize = 1024 * 1024;
/// Default pixel budget for desktop profile (8 MiP).
pub const DEFAULT_DESKTOP_MAX_PIXELS: usize = 8 * 1024 * 1024;

/// Active default pixel budget based on the `desktop` feature.
#[cfg(feature = "desktop")]
pub const DEFAULT_MAX_PIXELS: usize = DEFAULT_DESKTOP_MAX_PIXELS;
/// Active default pixel budget based on the `desktop` feature.
#[cfg(not(feature = "desktop"))]
pub const DEFAULT_MAX_PIXELS: usize = DEFAULT_EMBEDDED_MAX_PIXELS;

/// True when `path` has a supported image file extension.
pub fn is_image_path(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| {
        #[cfg(feature = "svg")]
        let supported = ["bmp", "png", "jpg", "jpeg", "webp", "svg"];
        #[cfg(not(feature = "svg"))]
        let supported = ["bmp", "png", "jpg", "jpeg", "webp"];
        supported.iter().any(|s| extension.eq_ignore_ascii_case(s))
    })
}

/// Decode an image using [`DEFAULT_MAX_PIXELS`].
pub fn decode(data: &[u8]) -> Option<DecodedImage> {
    decode_with_max_pixels(data, DEFAULT_MAX_PIXELS)
}

/// Decode an image while bounding total decoded pixels to `max_pixels`.
pub fn decode_with_max_pixels(data: &[u8], max_pixels: usize) -> Option<DecodedImage> {
    let options = DecoderOptions::new_safe()
        .set_max_width(4096)
        .set_max_height(4096)
        .inflate_set_limit(max_pixels.saturating_mul(8).saturating_add(4096))
        .png_set_strip_to_8bit(true);
    if data.starts_with(b"BM") {
        return decode_bmp_with_max_pixels(data, max_pixels);
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut decoder = zune_png::PngDecoder::new_with_options(ZCursor::new(data), options);
        decoder.decode_headers().ok()?;
        let (width, height) = decoder.dimensions()?;
        let count = checked_pixels_with_max(width, height, max_pixels)?;
        let colorspace = decoder.colorspace()?;
        let pixels = decoder.decode_raw().ok()?;
        return convert(width, height, count, pixels, colorspace);
    }
    if data.starts_with(b"\xff\xd8") {
        let options = options.jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
        decoder.decode_headers().ok()?;
        let (width, height) = decoder.dimensions()?;
        let count = checked_pixels_with_max(width, height, max_pixels)?;
        let pixels = decoder.decode().ok()?;
        return convert(width, height, count, pixels, ColorSpace::RGBA);
    }
    if data.starts_with(b"RIFF") && data.len() >= 12 && &data[8..12] == b"WEBP" {
        let cursor = no_std_io::io::Cursor::new(data);
        let mut decoder = ai_image_webp::WebPDecoder::new(cursor).ok()?;
        let (width, height) = decoder.dimensions();
        let width = width as usize;
        let height = height as usize;
        let count = checked_pixels_with_max(width, height, max_pixels)?;
        let has_alpha = decoder.has_alpha();
        let channels = if has_alpha { 4 } else { 3 };
        let mut raw = alloc::vec![0u8; count * channels];
        decoder.read_image(&mut raw).ok()?;
        let colorspace = if has_alpha {
            ColorSpace::RGBA
        } else {
            ColorSpace::RGB
        };
        return convert(width, height, count, raw, colorspace);
    }
    #[cfg(feature = "svg")]
    if data.starts_with(b"<svg")
        || data.starts_with(b"<?xml")
        || (data.len() > 10 && data[..data.len().min(256)].windows(4).any(|w| w == b"<svg"))
    {
        return svg::decode_svg(data);
    }
    None
}

pub(crate) fn checked_pixels_with_max(
    width: usize,
    height: usize,
    max_pixels: usize,
) -> Option<usize> {
    let count = width.checked_mul(height)?;
    (width > 0 && height > 0 && count <= max_pixels).then_some(count)
}

fn convert(
    width: usize,
    height: usize,
    count: usize,
    mut pixels: alloc::vec::Vec<u8>,
    colorspace: ColorSpace,
) -> Option<DecodedImage> {
    let channels = match colorspace {
        ColorSpace::RGBA => 4,
        ColorSpace::RGB => 3,
        ColorSpace::LumaA => 2,
        ColorSpace::Luma => 1,
        _ => return None,
    };
    if pixels.len() != count.checked_mul(channels)? {
        return None;
    }
    // Expand backwards in the existing allocation; never keep two full images.
    pixels.resize(count * 4, 0);
    for i in (0..count).rev() {
        let src = i * channels;
        let (r, g, b, a) = match channels {
            4 => (
                pixels[src],
                pixels[src + 1],
                pixels[src + 2],
                pixels[src + 3],
            ),
            3 => (pixels[src], pixels[src + 1], pixels[src + 2], 255),
            2 => (pixels[src], pixels[src], pixels[src], pixels[src + 1]),
            _ => (pixels[src], pixels[src], pixels[src], 255),
        };
        pixels[i * 4..i * 4 + 4].copy_from_slice(&[b, g, r, a]);
    }
    Some(DecodedImage {
        width: width as u32,
        height: height as u32,
        pixels,
    })
}

#[cfg(test)]
mod tests;
