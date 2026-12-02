//! Checks for the glyph rasterizer the whole window uses (ab_glyph_rasterizer, through egui and
//! ab_glyph). FontCraft ships a corrected copy of it in `vendor/ab_glyph_rasterizer` (see there):
//! the original dropped a sliver of a glyph's edge when a corner landed a hair left of the
//! glyph's box in its top row, and because coverage is summed over the whole bitmap, that turned
//! the entire box grey with the letter showing through – "BN Bungie" at 85 px, for example.

#[cfg(test)]
mod tests {
    use ab_glyph_rasterizer::{point, Rasterizer};

    /// Coverage of every pixel of a rectangle drawn as four lines (clockwise).
    fn rect(w: usize, h: usize, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<f32> {
        let mut r = Rasterizer::new(w, h);
        r.draw_line(point(x0, y0), point(x1, y0));
        r.draw_line(point(x1, y0), point(x1, y1));
        r.draw_line(point(x1, y1), point(x0, y1));
        r.draw_line(point(x0, y1), point(x0, y0));
        let mut out = vec![0.0; w * h];
        r.for_each_pixel(|i, a| out[i] = a.min(1.0));
        out
    }

    /// A rectangle whose top-left corner lies a hair outside the box (as floating point rounding
    /// does) must stay a clean rectangle: nothing outside it gets coverage.
    #[test]
    fn corner_just_outside_the_box() {
        let (w, h) = (20, 20);
        for eps in [1e-6_f32, 1e-4, 1e-3, 0.0] {
            let px = rect(w, h, -eps, 0.0, 6.0, 20.0);
            // right of the rectangle: empty in every row
            for y in 0..h {
                for x in 8..w {
                    assert!(px[y * w + x] < 0.01, "eps {eps}: pixel ({x},{y}) has coverage {}", px[y * w + x]);
                }
            }
            // inside: full
            assert!(px[5 * w + 2] > 0.99, "eps {eps}: inside not covered");
        }
    }

    /// The same at the top: a corner a hair above the box.
    #[test]
    fn corner_just_above_the_box() {
        let (w, h) = (20, 20);
        for eps in [1e-6_f32, 1e-4, 1e-3] {
            let px = rect(w, h, 0.0, -eps, 6.0, 20.0);
            for y in 0..h {
                for x in 8..w {
                    assert!(px[y * w + x] < 0.01, "eps {eps}: pixel ({x},{y}) has coverage {}", px[y * w + x]);
                }
            }
        }
    }
}
