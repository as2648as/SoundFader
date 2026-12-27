//! 模糊、飽和度與壓暗。

use super::picture::Picture;

/// 畫面使用的格式：寬、高 (u32，little-endian)，接著每個像素的紅、綠、藍、不透明度。
pub type Frame = Vec<u8>;

pub struct Look {
    /// 高斯模糊的標準差，單位是圖片的像素
    pub blur: f32,
    /// 1 是原本的顏色
    pub saturation: f32,
    /// 混入多少 `shade`，0 到 1
    pub dim: f32,
    pub shade: [f32; 3],
}

/// 計算用的圖，每個像素三個 f32。
struct Buffer {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

/// 模糊時先縮小再計算，輸出是原本的一半；看不出差別，但快很多。
pub fn render(picture: &Picture, look: &Look) -> Frame {
    let factor = match look.blur {
        blur if blur < 2.0 => 1,
        blur if blur < 4.0 => 2,
        blur if blur < 10.0 => 4,
        _ => 8,
    };
    let mut buffer = shrink(picture, factor);
    saturate(&mut buffer, look.saturation);
    blur(&mut buffer, look.blur / factor as f32);

    let half = if factor == 1 { 1 } else { 2 };
    let width = (picture.width as usize / half).max(1);
    let height = (picture.height as usize / half).max(1);
    let mut frame = Vec::with_capacity(8 + width * height * 4);
    frame.extend((width as u32).to_le_bytes());
    frame.extend((height as u32).to_le_bytes());
    let keep = 1.0 - look.dim;
    let mut noise = Noise(0x9e37_79b9);
    let columns: Vec<_> = (0..width)
        .map(|x| between(x, width, buffer.width))
        .collect();
    for y in 0..height {
        let (top, bottom, down) = between(y, height, buffer.height);
        for &(left, right, across) in &columns {
            let noise = noise.next();
            for channel in 0..3 {
                let at = |x: usize, y: usize| buffer.values[(y * buffer.width + x) * 3 + channel];
                let mix = |y| at(left, y) * (1.0 - across) + at(right, y) * across;
                let value = mix(top) * (1.0 - down) + mix(bottom) * down;
                // 加上不到一階的雜訊，暗的漸層才不會出現色帶
                let value = value * keep + look.shade[channel] * look.dim + noise;
                frame.push(value.round().clamp(0.0, 255.0) as u8);
            }
            frame.push(255);
        }
    }
    frame
}

/// 放大時，第 `index` 個點落在哪兩個來源點之間。
fn between(index: usize, size: usize, source: usize) -> (usize, usize, f32) {
    let position = (index as f32 + 0.5) * source as f32 / size as f32 - 0.5;
    let position = position.clamp(0.0, source as f32 - 1.0);
    let first = position as usize;
    (first, (first + 1).min(source - 1), position.fract())
}

/// 三角分布的雜訊，範圍是 -0.5 到 0.5。
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        ((self.0 & 0xffff) as f32 + (self.0 >> 16) as f32) / 131_070.0 - 0.5
    }
}

fn shrink(picture: &Picture, factor: usize) -> Buffer {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let mut buffer = Buffer {
        width: width.div_ceil(factor),
        height: height.div_ceil(factor),
        values: Vec::new(),
    };
    if factor == 1 {
        buffer.values = picture
            .pixels
            .iter()
            .map(|value| f32::from(*value))
            .collect();
        return buffer;
    }
    buffer.values.reserve(buffer.width * buffer.height * 3);
    for top in (0..height).step_by(factor) {
        for left in (0..width).step_by(factor) {
            let mut sums = [0_u32; 3];
            let (bottom, right) = ((top + factor).min(height), (left + factor).min(width));
            for y in top..bottom {
                let row = &picture.pixels[(y * width + left) * 3..(y * width + right) * 3];
                for pixel in row.as_chunks::<3>().0 {
                    for (sum, value) in sums.iter_mut().zip(pixel) {
                        *sum += u32::from(*value);
                    }
                }
            }
            let count = ((bottom - top) * (right - left)) as f32;
            buffer.values.extend(sums.map(|sum| sum as f32 / count));
        }
    }
    buffer
}

/// 算法和 CSS 的 `saturate()` 相同。
fn saturate(buffer: &mut Buffer, amount: f32) {
    if amount == 1.0 {
        return;
    }
    for pixel in buffer.values.as_chunks_mut::<3>().0 {
        let gray = pixel[0] * 0.213 + pixel[1] * 0.715 + pixel[2] * 0.072;
        for value in pixel {
            *value = (gray + (*value - gray) * amount).clamp(0.0, 255.0);
        }
    }
}

fn blur(buffer: &mut Buffer, sigma: f32) {
    if sigma < 0.05 {
        return;
    }
    let radius = (sigma * 3.0).ceil() as usize;
    let mut kernel: Vec<f32> = (0..=radius * 2)
        .map(|index| index as f32 - radius as f32)
        .map(|offset| (-offset * offset / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|weight| *weight /= total);

    let Buffer { width, height, .. } = *buffer;
    // 超出邊緣時重複最外面的點
    let clamp = |index: usize, size: usize| index.saturating_sub(radius).min(size - 1);
    let mut across = vec![0.0; buffer.values.len()];
    for y in 0..height {
        let row = &buffer.values[y * width * 3..][..width * 3];
        for x in 0..width {
            let target = &mut across[(y * width + x) * 3..][..3];
            for (offset, weight) in kernel.iter().enumerate() {
                let source = &row[clamp(x + offset, width) * 3..][..3];
                for (sum, value) in target.iter_mut().zip(source) {
                    *sum += value * weight;
                }
            }
        }
    }
    // 直向以整列累加，避免跨列跳躍讀取
    buffer.values.fill(0.0);
    for y in 0..height {
        let target = &mut buffer.values[y * width * 3..][..width * 3];
        for (offset, weight) in kernel.iter().enumerate() {
            let source = &across[clamp(y + offset, height) * width * 3..][..width * 3];
            for (sum, value) in target.iter_mut().zip(source) {
                *sum += value * weight;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADE: [f32; 3] = [10.0, 20.0, 30.0];

    /// 寬、高，以及指定位置的顏色。
    fn seen(frame: &Frame, x: usize, y: usize) -> (u32, u32, [i32; 3]) {
        let size = |at: usize| u32::from_le_bytes(frame[at..at + 4].try_into().unwrap());
        let at = 8 + (y * size(0) as usize + x) * 4;
        let color = [0, 1, 2].map(|channel| i32::from(frame[at + channel]));
        (size(0), size(4), color)
    }

    fn close(actual: [i32; 3], expected: [i32; 3]) -> bool {
        actual.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 1)
    }

    #[test]
    fn 單一顏色的圖_各種模糊度都維持原本的顏色與比例() {
        let picture = Picture::filled(402, 201, [200, 100, 50]);
        for blur in [0.0, 1.0, 3.0, 8.0, 60.0] {
            let look = Look {
                blur,
                saturation: 1.0,
                dim: 0.0,
                shade: SHADE,
            };
            let frame = render(&picture, &look);
            let (width, height, corner) = seen(&frame, 0, 0);
            assert_eq!(width, 2 * height + u32::from(height == 100), "{blur}");
            assert!(close(corner, [200, 100, 50]), "{blur} {corner:?}");
            let last = seen(&frame, width as usize - 1, height as usize - 1);
            assert!(close(last.2, [200, 100, 50]), "{blur} {last:?}");
        }
    }

    #[test]
    fn 壓暗與飽和度_依比例混入底色與灰階() {
        let picture = Picture::filled(4, 4, [200, 100, 50]);
        let look = |saturation, dim| Look {
            blur: 0.0,
            saturation,
            dim,
            shade: SHADE,
        };
        let color = |look| seen(&render(&picture, &look), 1, 1).2;
        assert!(close(color(look(1.0, 0.5)), [105, 60, 40]));
        // 灰階是 200 × 0.213 + 100 × 0.715 + 50 × 0.072 = 117.7
        assert!(close(color(look(0.0, 0.0)), [118, 118, 118]));
    }

    #[test]
    fn 模糊後_黑白交界變成漸層() {
        let mut picture = Picture::filled(200, 40, [0; 3]);
        picture.paste(&Picture::filled(100, 40, [255; 3]), 100, 0);
        let look = Look {
            blur: 12.0,
            saturation: 1.0,
            dim: 0.0,
            shade: SHADE,
        };
        let frame = render(&picture, &look);
        let at = |x: usize| seen(&frame, x / 2, 10).2[0];
        assert!(at(4) < 3 && at(196) > 252);
        // 一個標準差的位置約是 16% 與 84%
        assert!((at(88) - 41).abs() < 12, "{}", at(88));
        assert!((at(112) - 214).abs() < 12, "{}", at(112));
    }
}
