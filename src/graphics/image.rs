mod shrink;
mod soften;
mod svg;

use std::any::TypeId;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread;

use png::{ColorType, Decoder, Transformations};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::changes;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

const JPEG_SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];

// rgba pixels with plain, not premultiplied, alpha
pub struct Bitmap {
    width: u32,
    height: u32,

    // shared with the gpu, which draws from the same pixels instead of a copy
    pub pixels: Arc<Vec<u8>>,
}

impl Bitmap {
    // one clear pixel, for a texture slot that has to hold something
    pub fn empty() -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: Arc::new(vec![0; 4]),
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }
}

/*
 * what a window waiting on an image counts as having read, so a finished
 * decode only draws the windows still missing a picture, not every window
 */
struct Decoded;

// a file, the size it is shrunk to cover (none for its own size), and how far it is blurred
type Key = (PathBuf, Option<(u32, u32)>, u32);

// every image asked for: none while it is still decoding, or when it could not be read
static LOADED: LazyLock<Mutex<HashMap<Key, Option<Arc<Bitmap>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// the widest and tallest monitors seen so far, in real pixels, 0 before the first
static LARGEST_SCREEN: Mutex<(u32, u32)> = Mutex::new((0, 0));

/*
 * decoding a large image takes long enough to drop frames, so it happens
 * on its own thread; until it is done this gives none and the image is
 * left out, then the window is woken to draw it
 */
pub fn load(path: &Path, cover: Option<(u32, u32)>, blur: u32) -> Option<Arc<Bitmap>> {
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);

    let key = (path.to_path_buf(), cover, blur);

    if let Some(image) = loaded.get(&key) {
        if image.is_none() {
            changes::note_read(TypeId::of::<Decoded>());
        }

        return image.clone();
    }

    loaded.insert(key.clone(), None);

    thread::spawn(move || decode(key));

    changes::note_read(TypeId::of::<Decoded>());

    None
}

fn decode(key: Key) {
    let (path, cover, blur) = &key;

    /*
     * no window can show more pixels than its monitor has, so an image
     * without a thumbnail still shrinks to cover the largest one
     */
    let target = cover.or_else(largest_screen);

    // a broken file stays empty instead of taking the shell down; svgs only
    // get a real display size from an explicit thumbnail, never the monitor max
    let Some(image) = read_for(path, *cover) else {
        return;
    };

    // only the small copy is kept, the full size one is dropped here
    let image = match target {
        Some((width, height)) => shrink::to_cover(image, width, height),
        None => image,
    };

    // blurred after shrinking, where there are far fewer pixels to average
    let image = soften::soften(image, *blur);

    LOADED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, Some(Arc::new(image)));

    changes::mark(TypeId::of::<Decoded>());
}

/*
 * called for every monitor before its windows open, so images decoded
 * for them already know how big they can ever be shown
 */
pub fn note_screen(width: u32, height: u32) {
    let mut largest = LARGEST_SCREEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    largest.0 = largest.0.max(width);
    largest.1 = largest.1.max(height);
}

// none before any monitor is known, then the image keeps its own size
fn largest_screen() -> Option<(u32, u32)> {
    let (width, height) = *LARGEST_SCREEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    if width == 0 || height == 0 {
        return None;
    }

    Some((width, height))
}

/*
 * frees a full size image no window shows anymore; small copies stay,
 * they cost little and decoding them again is slow
 */
pub fn forget(image: &Arc<Bitmap>) {
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);

    loaded.retain(|(_, cover, _), kept| {
        let same = kept.as_ref().is_some_and(|kept| Arc::ptr_eq(kept, image));

        cover.is_some() || !same
    });
}

// none for a file that can't be read or decoded, like one still being written
pub fn read(path: &Path) -> Option<Bitmap> {
    read_for(path, None)
}

// target is the largest box the picture will be shown in, used to rasterize
// an svg sharply at the right size instead of a fixed one
// a hostile or accidental huge file must not eat all memory before decoding
const MAX_IMAGE_FILE: u64 = 128 * 1024 * 1024;

// decoded pictures are bounded too; 8K is about 33 megapixels
const MAX_IMAGE_PIXELS: u64 = 40_000_000;

fn pixels_allowed(width: u32, height: u32) -> bool {
    u64::from(width)
        .checked_mul(u64::from(height))
        .is_some_and(|pixels| pixels > 0 && pixels <= MAX_IMAGE_PIXELS)
}

fn read_for(path: &Path, target: Option<(u32, u32)>) -> Option<Bitmap> {
    let file = std::fs::File::open(path).ok()?;

    let mut bytes = Vec::new();

    file.take(MAX_IMAGE_FILE + 1).read_to_end(&mut bytes).ok()?;

    if bytes.len() as u64 > MAX_IMAGE_FILE {
        return None;
    }

    // the file's first bytes say its format, whatever its name ends in
    if bytes.starts_with(&PNG_SIGNATURE) {
        return decode_png(&bytes);
    }

    if bytes.starts_with(&JPEG_SIGNATURE) {
        return decode_jpeg(&bytes);
    }

    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
    {
        let longest = target
            .map(|(width, height)| width.max(height) as f32)
            .unwrap_or(256.0);

        return svg::rasterize_to(&bytes, longest);
    }

    // only png, jpeg and svg are supported
    None
}

fn decode_png(bytes: &[u8]) -> Option<Bitmap> {
    let mut decoder = Decoder::new(Cursor::new(bytes));

    // palettes, tiny bit depths and 16 bit samples all turn into plain 8 bit channels
    decoder.set_transformations(Transformations::normalize_to_color8());

    let mut reader = decoder.read_info().ok()?;

    let info = reader.info();

    if !pixels_allowed(info.width, info.height) {
        return None;
    }

    let size = reader.output_buffer_size()?;

    let mut pixels = vec![0; size];

    let frame = reader.next_frame(&mut pixels).ok()?;

    pixels.truncate(frame.buffer_size());

    let bitmap = Bitmap {
        width: frame.width,
        height: frame.height,
        pixels: Arc::new(expand(pixels, frame.color_type)),
    };

    Some(bitmap)
}

// fills in the channels a png left out, so every pixel is red, green, blue, alpha
fn expand(pixels: Vec<u8>, color_type: ColorType) -> Vec<u8> {
    match color_type {
        // already four channels, so the decoded buffer is kept instead of copied
        ColorType::Rgba => pixels,

        ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),

        ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[0], pixel[0], pixel[1]])
            .collect(),

        ColorType::Grayscale => pixels
            .iter()
            .flat_map(|&gray| [gray, gray, gray, 255])
            .collect(),

        ColorType::Indexed => panic!("failed to decode png: palette was not expanded"),
    }
}

fn decode_jpeg(bytes: &[u8]) -> Option<Bitmap> {
    // a bitmap has four channels, jpeg only stores three
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);

    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);

    // parse the headers first, so a crafted huge size is rejected before allocation
    decoder.decode_headers().ok()?;

    let info = decoder.info()?;

    if !pixels_allowed(u32::from(info.width), u32::from(info.height)) {
        return None;
    }

    let pixels = decoder.decode().ok()?;

    let bitmap = Bitmap {
        width: u32::from(info.width),
        height: u32::from(info.height),
        pixels: Arc::new(pixels),
    };

    Some(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_caps_reject_hostile_dimensions() {
        assert!(pixels_allowed(3840, 2160));
        assert!(pixels_allowed(7680, 4320));
        assert!(!pixels_allowed(0, 10));
        assert!(!pixels_allowed(100_000, 100_000));
        assert!(!pixels_allowed(u32::MAX, u32::MAX));
    }
}
