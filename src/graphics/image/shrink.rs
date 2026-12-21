use std::sync::Arc;

use super::Bitmap;

/*
 * scales the image down until it only just covers width by height, each
 * new pixel the average of the pixels it stands for; an image already that
 * small is left as it is
 */
pub fn to_cover(image: Bitmap, width: u32, height: u32) -> Bitmap {
    let scale_x = width as f32 / image.width as f32;
    let scale_y = height as f32 / image.height as f32;

    let scale = f32::max(scale_x, scale_y);

    if scale >= 1.0 {
        return image;
    }

    let new_width = ((image.width as f32 * scale).ceil() as u32).max(1);
    let new_height = ((image.height as f32 * scale).ceil() as u32).max(1);

    let mut pixels = Vec::with_capacity(new_width as usize * new_height as usize * 4);

    for y in 0..new_height {
        let top = ((u64::from(y) * u64::from(image.height)) / u64::from(new_height)) as u32;
        let bottom = (((u64::from(y) + 1) * u64::from(image.height)) / u64::from(new_height))
            .max(u64::from(top) + 1) as u32;

        for x in 0..new_width {
            let left = ((u64::from(x) * u64::from(image.width)) / u64::from(new_width)) as u32;
            let right = (((u64::from(x) + 1) * u64::from(image.width)) / u64::from(new_width))
                .max(u64::from(left) + 1) as u32;

            pixels.extend(average(&image, left, right, top, bottom));
        }
    }

    Bitmap {
        width: new_width,
        height: new_height,
        pixels: Arc::new(pixels),
    }
}

// the mean of every channel over the pixels from left to right and top to
// bottom, weighted by alpha so transparent pixels don't darken the edges
fn average(image: &Bitmap, left: u32, right: u32, top: u32, bottom: u32) -> [u8; 4] {
    let mut weighted = [0u64; 3];
    let mut alpha = 0u64;

    for y in top..bottom {
        for x in left..right {
            let start = ((u64::from(y) * u64::from(image.width) + u64::from(x)) * 4) as usize;

            let a = u64::from(image.pixels[start + 3]);

            alpha += a;

            for channel in 0..3 {
                weighted[channel] += u64::from(image.pixels[start + channel]) * a;
            }
        }
    }

    let count = u64::from(right - left) * u64::from(bottom - top);

    if alpha == 0 {
        return [0, 0, 0, 0];
    }

    [
        (weighted[0] / alpha) as u8,
        (weighted[1] / alpha) as u8,
        (weighted[2] / alpha) as u8,
        (alpha / count) as u8,
    ]
}
