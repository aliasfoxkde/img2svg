//! Morphological helpers for binary layer masks.
//!
//! Masks are RGBA byte slices where black marks the shape and white is
//! background, matching the buffers handed to the Potrace bridge.

/// Dilate a mask by `radius` pixels (black is the shape).
pub fn grow(mask: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    let mut out = mask.to_vec();
    for y in 0..height {
        for x in 0..width {
            if mask[(y * width + x) * 4] != 0 {
                continue;
            }
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(width - 1);
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(height - 1);
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let neighbor = (ny * width + nx) * 4;
                    out[neighbor] = 0;
                    out[neighbor + 1] = 0;
                    out[neighbor + 2] = 0;
                }
            }
        }
    }
    out
}

/// Dilate a mask by `radius` pixels, but only into pixels that `allowed`
/// marks as shape. Used to overlap neighboring layers without growing the
/// outer silhouette.
pub fn grow_within(
    mask: &[u8],
    allowed: &[u8],
    width: usize,
    height: usize,
    radius: usize,
) -> Vec<u8> {
    let mut out = mask.to_vec();
    for y in 0..height {
        for x in 0..width {
            if mask[(y * width + x) * 4] != 0 {
                continue;
            }
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(width - 1);
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(height - 1);
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let neighbor = (ny * width + nx) * 4;
                    if allowed[neighbor] != 0 {
                        continue;
                    }
                    out[neighbor] = 0;
                    out[neighbor + 1] = 0;
                    out[neighbor + 2] = 0;
                }
            }
        }
    }
    out
}

/// Erode a mask by `radius` pixels (black is the shape).
pub fn erode(mask: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
    let mut out = mask.to_vec();
    for y in 0..height {
        for x in 0..width {
            let offset = (y * width + x) * 4;
            if mask[offset] != 0 {
                continue;
            }
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(width - 1);
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(height - 1);
            let mut solid = true;
            'scan: for ny in y0..=y1 {
                for nx in x0..=x1 {
                    if mask[(ny * width + nx) * 4] != 0 {
                        solid = false;
                        break 'scan;
                    }
                }
            }
            if !solid {
                out[offset] = 255;
                out[offset + 1] = 255;
                out[offset + 2] = 255;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(width: usize, x: usize, y: usize) -> Vec<u8> {
        let mut mask = vec![255u8; width * width * 4];
        let offset = (y * width + x) * 4;
        mask[offset] = 0;
        mask[offset + 1] = 0;
        mask[offset + 2] = 0;
        mask
    }

    fn black(mask: &[u8]) -> usize {
        mask.iter().step_by(4).filter(|value| **value == 0).count()
    }

    #[test]
    fn grow_and_erode_round_trip() {
        let mask = dot(5, 2, 2);
        let grown = grow(&mask, 5, 5, 1);
        assert_eq!(black(&grown), 9);
        assert_eq!(black(&erode(&grown, 5, 5, 1)), 1);
    }

    #[test]
    fn grow_within_stays_inside_the_allowed_shape() {
        let mask = dot(5, 2, 2);
        let mut allowed = vec![255u8; 5 * 5 * 4];
        let offset = (2 * 5 + 3) * 4;
        allowed[offset] = 0;
        allowed[offset + 1] = 0;
        allowed[offset + 2] = 0;
        let grown = grow_within(&mask, &allowed, 5, 5, 1);
        assert_eq!(grown[(2 * 5 + 3) * 4], 0);
        assert_eq!(grown[(2 * 5 + 1) * 4], 255);
    }

    #[test]
    fn zero_radius_is_a_no_op() {
        let mask = dot(4, 1, 1);
        assert_eq!(grow(&mask, 4, 4, 0), mask);
        assert_eq!(erode(&mask, 4, 4, 0), mask);
    }
}
