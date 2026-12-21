use std::env;
use std::fs::{self, OpenOptions};
use std::io::BufWriter;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};

use png::{BitDepth, ColorType, Encoder};

use crate::Value;

// the spec renamed this hint twice, senders still use all three names
const DATA_HINTS: [&str; 3] = ["image-data", "image_data", "icon_data"];

const PATH_HINTS: [&str; 2] = ["image-path", "image_path"];

const FOLDER: &str = "loki-notifications";

// each saved image gets a new name, so a replaced notification never shows a cached old one
static NEXT_NAME: AtomicU32 = AtomicU32::new(0);

/*
 * raw pixels are written to a png, so they are drawn like any image
 * file; a sender's own image path comes back as it was sent
 */
pub fn read(hints: &Value) -> String {
    for name in DATA_HINTS {
        if let Some(path) = save(hints.get(name)) {
            return path.to_string_lossy().into_owned();
        }
    }

    for name in PATH_HINTS {
        let path = hints.get(name).text();

        if !path.is_empty() {
            return String::from(path);
        }
    }

    String::new()
}

// only images saved here are removed, never a file the sender owns
pub fn remove(image: &str) {
    let Some(folder) = folder() else {
        return;
    };

    let path = Path::new(image);

    if path.parent() == Some(folder.as_path()) {
        let _ = fs::remove_file(path);
    }
}

fn current_uid() -> u32 {
    unsafe { libc::getuid() }
}

fn folder() -> Option<PathBuf> {
    if let Some(runtime) = env::var_os("XDG_RUNTIME_DIR") {
        let runtime = PathBuf::from(runtime);

        if runtime.is_absolute() {
            return Some(runtime.join(FOLDER));
        }
    }

    // no runtime folder: keep a private per-user folder instead of a shared /tmp name
    let folder = env::temp_dir().join(format!("loki-notifications-{}", current_uid()));

    ensure_private_folder(&folder)?;

    Some(folder)
}

// creates or checks a folder only this user can use, refusing symlinks and other owners
fn ensure_private_folder(folder: &Path) -> Option<()> {
    match fs::symlink_metadata(folder) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink()
                || !metadata.is_dir()
                || metadata.uid() != current_uid()
            {
                return None;
            }

            fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).ok()?;
        }

        Err(_) => {
            if let Some(parent) = folder.parent() {
                fs::create_dir_all(parent).ok()?;
            }

            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder.create(folder).ok()?;
        }
    }

    Some(())
}

// a notification image is an icon, not a wallpaper; keep hostile hints from
// asking for a huge allocation or billions of pixels
const MAX_SIDE: usize = 8192;

const MAX_PIXELS: usize = 4_000_000;

// the hint is (width, height, rowstride, has_alpha, bits_per_sample, channels, data)
fn save(hint: &Value) -> Option<PathBuf> {
    let [width, height, rowstride, _has_alpha, bits, channels, data] = hint.list() else {
        return None;
    };

    let size = |value: &Value| -> Option<usize> {
        let number = value.number();

        if !number.is_finite() || number <= 0.0 || number.fract() != 0.0 {
            return None;
        }

        let number = number as usize;

        (number <= MAX_SIDE).then_some(number)
    };

    let width = size(width)?;
    let height = size(height)?;

    let channels_number = channels.number();

    if !channels_number.is_finite() || channels_number.fract() != 0.0 {
        return None;
    }

    let channels = channels_number as usize;

    // the spec only allows 8 bit rgb or rgba
    if bits.number() != 8.0 || !(channels == 3 || channels == 4) {
        return None;
    }

    let rowstride_number = rowstride.number();

    if !rowstride_number.is_finite() || rowstride_number <= 0.0 || rowstride_number.fract() != 0.0 {
        return None;
    }

    let rowstride = rowstride_number as usize;

    let minimum_rowstride = width.checked_mul(channels)?;

    if rowstride < minimum_rowstride {
        return None;
    }

    let data = data.list();

    if data.len() < rowstride.checked_mul(height)? {
        return None;
    }

    let pixel_count = width.checked_mul(height)?;

    if pixel_count > MAX_PIXELS {
        return None;
    }

    let capacity = pixel_count.checked_mul(4)?;

    let mut pixels = Vec::new();
    pixels.try_reserve(capacity).ok()?;

    for y in 0..height {
        for x in 0..width {
            let start = y
                .checked_mul(rowstride)?
                .checked_add(x.checked_mul(channels)?)?;

            let pixel = data.get(start..start.checked_add(channels)?)?;

            for channel in pixel {
                pixels.push(channel.number() as u8);
            }

            if channels == 3 {
                pixels.push(255);
            }
        }
    }

    let folder = folder()?;

    ensure_private_folder(&folder)?;

    let number = NEXT_NAME.fetch_add(1, Ordering::Relaxed);

    let path = folder.join(format!("{}-{number}.png", process::id()));

    let file = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .ok()?,
    );

    let written = (|| {
        let mut encoder = Encoder::new(file, width as u32, height as u32);

        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);

        encoder
            .write_header()
            .ok()?
            .write_image_data(&pixels)
            .ok()?;

        Some(())
    })();

    if written.is_none() {
        let _ = fs::remove_file(&path);

        return None;
    }

    Some(path)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::graphics::image;

    fn hint(width: f64, height: f64, rowstride: f64, channels: f64, data: Vec<Value>) -> Value {
        let number = |value: f64| Value::Number(value);

        Value::List(vec![
            number(width),
            number(height),
            number(rowstride),
            Value::Bool(true),
            number(8.0),
            number(channels),
            Value::List(data),
        ])
    }

    #[test]
    fn rejects_unreasonable_sizes_without_allocating() {
        let huge = hint(1e12, 1e12, 0.0, 4.0, Vec::new());

        assert!(save(&huge).is_none());

        let wide = hint(100.0, 100.0, 400.0, 4.0, Vec::new());

        assert!(save(&wide).is_none());
    }

    #[test]
    fn rejects_rowstride_that_cannot_hold_a_row() {
        let number = |value: f64| Value::Number(value);

        let bad = hint(2.0, 1.0, 1.0, 3.0, vec![number(0.0); 6]);

        assert!(save(&bad).is_none());
    }

    #[test]
    fn saves_image_data_as_png() {
        let number = |value: f64| Value::Number(value);

        // two rgb pixels in a row padded to 8 bytes
        let bytes = [255.0, 0.0, 0.0, 0.0, 255.0, 0.0, 9.0, 9.0];

        let hint = Value::List(vec![
            number(2.0),
            number(1.0),
            number(8.0),
            Value::Bool(false),
            number(8.0),
            number(3.0),
            Value::List(bytes.map(number).to_vec()),
        ]);

        let hints = Value::Map(BTreeMap::from([(String::from("image-data"), hint)]));

        let path = read(&hints);

        let bitmap = image::read(Path::new(&path)).expect("failed to read saved image");

        remove(&path);

        assert_eq!(*bitmap.pixels, [255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(!Path::new(&path).exists());
    }
}
