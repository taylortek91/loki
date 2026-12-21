use std::sync::Arc;

use super::Bitmap;

/*
 * blurs the image by averaging each pixel with its neighbours up to
 * radius away, first along rows and then along columns; three rounds
 * of that look close to a gaussian blur
 */
pub fn soften(mut image: Bitmap, radius: u32) -> Bitmap {
    if radius == 0 {
        return image;
    }

    for _ in 0..3 {
        image.pixels = Arc::new(pass(&image, radius, 1, 0));
        image.pixels = Arc::new(pass(&image, radius, 0, 1));
    }

    image
}

// one box blur along x when step_x is 1, or along y when step_y is 1.
// sums are kept premultiplied in u64 with a sliding prefix sum, so big radii
// stay fast and never overflow
fn pass(image: &Bitmap, radius: u32, step_x: u32, _step_y: u32) -> Vec<u8> {
    let width = image.width as usize;
    let height = image.height as usize;
    let radius = radius as i64;
    let count = radius as u64 * 2 + 1;

    let horizontal = step_x == 1;

    let lines = if horizontal { height } else { width };
    let len = if horizontal { width } else { height };

    let index = |i: usize, line: usize| -> usize {
        let (x, y) = if horizontal { (i, line) } else { (line, i) };

        (y * width + x) * 4
    };

    let premultiply = |index: usize| -> [u64; 4] {
        let alpha = u64::from(image.pixels[index + 3]);

        [
            u64::from(image.pixels[index]) * alpha,
            u64::from(image.pixels[index + 1]) * alpha,
            u64::from(image.pixels[index + 2]) * alpha,
            alpha,
        ]
    };

    let mut blurred = vec![0; image.pixels.len()];

    for line in 0..lines {
        let mut prefix = vec![[0u64; 4]; len + 1];

        for i in 0..len {
            let pixel = premultiply(index(i, line));
            let previous = prefix[i];

            prefix[i + 1] = [
                previous[0] + pixel[0],
                previous[1] + pixel[1],
                previous[2] + pixel[2],
                previous[3] + pixel[3],
            ];
        }

        let first = premultiply(index(0, line));
        let last = premultiply(index(len - 1, line));

        for i in 0..len {
            let left = i as i64 - radius;
            let right = i as i64 + radius;

            let low = left.max(0) as usize;
            let high = right.min(len as i64 - 1) as usize;

            let mut sum = [0u64; 4];

            for channel in 0..4 {
                sum[channel] = prefix[high + 1][channel] - prefix[low][channel];

                if left < 0 {
                    sum[channel] += first[channel] * (-left) as u64;
                }

                if right >= len as i64 {
                    sum[channel] += last[channel] * (right - (len as i64 - 1)) as u64;
                }
            }

            let target = index(i, line);

            if sum[3] == 0 {
                blurred[target..target + 4].fill(0);

                continue;
            }

            for channel in 0..3 {
                blurred[target + channel] = (sum[channel] / sum[3]) as u8;
            }

            blurred[target + 3] = (sum[3] / count) as u8;
        }
    }

    blurred
}

#[cfg(test)]
mod tests {
    use super::*;

    // a hard black to white edge turns into a ramp, and flat areas stay flat
    #[test]
    fn edge_becomes_ramp() {
        let width = 16;

        let mut pixels = Vec::new();

        for x in 0..width {
            let value = if x < width / 2 { 0 } else { 255 };

            pixels.extend([value, value, value, 255]);
        }

        let image = soften(
            Bitmap {
                width,
                height: 1,
                pixels: Arc::new(pixels),
            },
            2,
        );

        let red: Vec<u8> = image.pixels.chunks(4).map(|pixel| pixel[0]).collect();

        assert_eq!(red[0], 0);
        assert_eq!(red[15], 255);

        assert!(
            red[7] > 0 && red[8] < 255,
            "the edge should soften: {red:?}"
        );

        assert!(
            red.windows(2).all(|pair| pair[0] <= pair[1]),
            "should only rise: {red:?}"
        );
    }
}
