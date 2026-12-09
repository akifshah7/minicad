//! A picture in memory, 0x00RRGGBB per pixel, and the few drawing operations
//! the program needs. Everything the window shows is drawn here first, so a
//! saved picture and the screen are the same pixels.

use crate::font;
use crate::geom::{Point, arc_bounds, sin_cos_deg};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    /// One past the last column and row.
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x0: x, y0: y, x1: x + w, y1: y + h }
    }

    pub fn w(&self) -> i32 {
        self.x1 - self.x0
    }

    pub fn h(&self) -> i32 {
        self.y1 - self.y0
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    fn intersect(&self, o: Rect) -> Rect {
        Rect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
}

/// How a stroke is broken into dashes: the lengths, in pixels, of what is
/// drawn and what is skipped in turn, repeated along it. A line is measured
/// from its first point and an arc from its start, counterclockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// Drawn, skipped, drawn, skipped: the first `count` of them.
    parts: [f64; Dash::PARTS],
    count: usize,
    /// How far into the pattern the stroke begins. The strokes of one
    /// outline are given one after the other where the last left off, so
    /// the pattern runs on through the corners between them.
    pub phase: f64,
    /// The pattern is measured from the far end of the stroke back to its
    /// beginning: for an arc that its outline goes round clockwise.
    pub back: bool,
}

impl Dash {
    /// The most parts a pattern can have: two dashes and the gaps after them.
    pub const PARTS: usize = 4;

    /// Dashes `on` long with gaps of `off` between them.
    pub const fn even(on: f64, off: f64) -> Dash {
        Dash { parts: [on, off, 0.0, 0.0], count: 2, phase: 0.0, back: false }
    }

    /// The pattern `parts` is: drawn and skipped lengths in turn, two or
    /// four of them, each `by` times as long.
    pub fn of(parts: &[f64], by: f64) -> Dash {
        debug_assert!(parts.len() == 2 || parts.len() == Dash::PARTS);
        let mut own = [0.0; Dash::PARTS];
        for (to, from) in own.iter_mut().zip(parts) {
            *to = from * by;
        }
        Dash { parts: own, count: parts.len().min(Dash::PARTS) & !1, phase: 0.0, back: false }
    }

    /// The length after which the pattern repeats.
    pub fn period(&self) -> f64 {
        self.parts[..self.count].iter().sum()
    }

    /// The same pattern `by` times the size, begun as far into it in proportion.
    pub fn by(self, by: f64) -> Dash {
        Dash { parts: self.parts.map(|part| part * by), phase: self.phase * by, ..self }
    }

    /// What is drawn and what is skipped in turn, in one round of it.
    pub fn parts(&self) -> &[f64] {
        &self.parts[..self.count]
    }

    /// The shortest of its dashes and gaps.
    pub fn shortest(&self) -> f64 {
        self.parts().iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// The same pattern for a stroke that begins `phase` pixels into it.
    pub fn from(self, phase: f64) -> Dash {
        Dash { phase, ..self }
    }

    /// The same pattern measured from the far end of the stroke.
    pub fn backwards(self, back: bool) -> Dash {
        Dash { back, ..self }
    }

    /// Whether the point `along` pixels from the beginning of a stroke
    /// `length` long is in a dash.
    #[cfg(test)]
    pub fn covers(&self, along: f64, length: f64) -> bool {
        self.inside(along, length) >= 0.0
    }

    /// How far inside a dash the point `along` pixels from the beginning of
    /// a stroke `length` long is: negative in a gap, by how far it is to
    /// the nearest dash.
    pub fn inside(&self, along: f64, length: f64) -> f64 {
        let period = self.period();
        let at = self.phase + if self.back { length - along } else { along };
        let m = at.rem_euclid(period);
        // The first dash of the next round is the nearest one to the end of the last gap.
        let mut best = m - period;
        let mut from = 0.0;
        for pair in self.parts[..self.count].chunks(2) {
            best = best.max((m - from).min(from + pair[0] - m));
            from += pair[0] + pair[1];
        }
        best
    }
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    clip: Rect,
}

pub fn mix(under: u32, over: u32, alpha: f64) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 256.0).round() as u32;
    let ch = |shift: u32| {
        let u = (under >> shift) & 0xff;
        let o = (over >> shift) & 0xff;
        ((u * (256 - a) + o * a) >> 8) << shift
    };
    ch(16) | ch(8) | ch(0)
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![0; w * h], clip: Rect::new(0, 0, w as i32, h as i32) }
    }

    fn full(&self) -> Rect {
        Rect::new(0, 0, self.w as i32, self.h as i32)
    }

    /// Limits all drawing to `r` until the next call.
    pub fn set_clip(&mut self, r: Rect) {
        self.clip = r.intersect(self.full());
    }

    pub fn clear_clip(&mut self) {
        self.clip = self.full();
    }

    #[cfg(test)]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.px[y as usize * self.w + x as usize]
    }

    fn blend(&mut self, x: i32, y: i32, color: u32, alpha: f64) {
        if alpha > 0.0 && self.clip.contains(x, y) {
            let i = y as usize * self.w + x as usize;
            self.px[i] = mix(self.px[i], color, alpha);
        }
    }

    pub fn fill_rect(&mut self, r: Rect, color: u32) {
        let r = r.intersect(self.clip);
        // Nothing of it is in the picture. One far off to the right would
        // otherwise begin its row beyond the end of the pixels.
        if r.x0 >= r.x1 {
            return;
        }
        for y in r.y0..r.y1 {
            let row = y as usize * self.w;
            self.px[row + r.x0 as usize..row + r.x1 as usize].fill(color);
        }
    }

    /// Lays `color` over `r` thinly: `alpha` of it, the rest what was there.
    pub fn tint_rect(&mut self, r: Rect, color: u32, alpha: f64) {
        let r = r.intersect(self.clip);
        if r.x0 >= r.x1 {
            return;
        }
        for y in r.y0..r.y1 {
            let row = y as usize * self.w;
            for px in &mut self.px[row + r.x0 as usize..row + r.x1 as usize] {
                *px = mix(*px, color, alpha);
            }
        }
    }

    /// A one-pixel horizontal line across pixels `x0..x1` of row `y`.
    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, color: u32) {
        self.fill_rect(Rect { x0, y0: y, x1, y1: y + 1 }, color);
    }

    /// A one-pixel vertical line across pixels `y0..y1` of column `x`.
    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, color: u32) {
        self.fill_rect(Rect { x0: x, y0, x1: x + 1, y1 }, color);
    }

    /// A smooth straight line `width` pixels wide between two points given in
    /// continuous pixel coordinates. Exactly horizontal and vertical lines are
    /// moved onto the pixel row or column they fall in, so they stay sharp.
    /// The points may be any distance outside the picture.
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64), width: f64, color: u32, dash: Option<Dash>) {
        let ((mut ax, mut ay), (mut bx, mut by)) = (a, b);
        if !(ax.is_finite() && ay.is_finite() && bx.is_finite() && by.is_finite()) {
            return;
        }
        if ay == by {
            ay = ay.floor() + 0.5;
            by = ay;
        }
        if ax == bx {
            ax = ax.floor() + 0.5;
            bx = ax;
        }
        let (dx, dy) = (bx - ax, by - ay);
        let len = dx.hypot(dy);
        if len == 0.0 {
            return;
        }
        let reach = width / 2.0 + 0.5;
        // Keep only the part near the clip rectangle (Liang-Barsky), so the
        // loop below never walks further than the picture is wide.
        let pad = reach + 1.0;
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let edges = [
            (-dx, ax - (self.clip.x0 as f64 - pad)),
            (dx, (self.clip.x1 as f64 + pad) - ax),
            (-dy, ay - (self.clip.y0 as f64 - pad)),
            (dy, (self.clip.y1 as f64 + pad) - ay),
        ];
        for (p, q) in edges {
            if p == 0.0 {
                if q < 0.0 {
                    return;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
            }
        }
        if t0 > t1 {
            return;
        }
        let (cx0, cy0) = (ax + t0 * dx, ay + t0 * dy);
        let (cx1, cy1) = (ax + t1 * dx, ay + t1 * dy);
        let (ux, uy) = (dx / len, dy / len);
        // Distances along the line are measured from the kept part's start,
        // which is near the picture even when the real start is not.
        let (skipped, kept) = (t0 * len, (t1 - t0) * len);

        // Coverage of the pixel centred at (px, py): how far inside the
        // line's outline it is, measured across the line and past its ends.
        let coverage = |px: f64, py: f64| -> f64 {
            let (rx, ry) = (px - cx0, py - cy0);
            let along = rx * ux + ry * uy;
            let near = along.clamp(0.0, kept);
            // Both parts are a few pixels at most, so a plain square root is safe.
            let (ox, oy) = (rx - near * ux, ry - near * uy);
            let dist = (ox * ox + oy * oy).sqrt();
            let across = reach - dist;
            match dash {
                // How far inside a dash the pixel is, so dashes end as
                // smoothly as the line's sides.
                Some(d) => across.min(d.inside(along + skipped, len) + 0.5),
                None => across,
            }
        };

        if dx.abs() >= dy.abs() {
            let (xa, xb) = (cx0.min(cx1), cx0.max(cx1));
            // Height of the line's outline measured straight up and down.
            let span = reach * len / dx.abs();
            for x in (xa - reach).floor() as i32..=(xb + reach).floor() as i32 {
                let xc = (x as f64 + 0.5).clamp(xa, xb);
                let yc = ay + (xc - ax) / dx * dy;
                for y in (yc - span).floor() as i32..=(yc + span).floor() as i32 {
                    self.blend(x, y, color, coverage(x as f64 + 0.5, y as f64 + 0.5));
                }
            }
        } else {
            let (ya, yb) = (cy0.min(cy1), cy0.max(cy1));
            let span = reach * len / dy.abs();
            for y in (ya - reach).floor() as i32..=(yb + reach).floor() as i32 {
                let yc = (y as f64 + 0.5).clamp(ya, yb);
                let xc = ax + (yc - ay) / dy * dx;
                for x in (xc - span).floor() as i32..=(xc + span).floor() as i32 {
                    self.blend(x, y, color, coverage(x as f64 + 0.5, y as f64 + 0.5));
                }
            }
        }
    }

    /// A smooth circle outline, or part of one, `width` pixels wide. Centre
    /// and radius are in continuous pixels and may be far larger than the
    /// picture. `sweep` is `None` for the whole circle, or the start and end
    /// angles in degrees of an arc that runs counterclockwise as seen with Y
    /// up (the way drawings are shown), so 90 degrees is towards the top.
    pub fn arc(
        &mut self,
        center: (f64, f64),
        r: f64,
        sweep: Option<(f64, f64)>,
        width: f64,
        color: u32,
        dash: Option<Dash>,
    ) {
        let (cx, cy) = center;
        if !(cx.is_finite() && cy.is_finite() && r.is_finite() && r >= 0.0) {
            return;
        }
        let reach = width / 2.0 + 0.5;
        let (outer, inner) = (r + reach, r - reach);

        // An arc is described by the directions of its two ends (Y up) and
        // where they are; a whole circle has neither.
        struct Ends {
            from: (f64, f64),
            to: (f64, f64),
            wide: bool,
            p0: (f64, f64),
            p1: (f64, f64),
        }
        let ends = sweep.map(|(start, end)| {
            let ((s0, c0), (s1, c1)) = (sin_cos_deg(start), sin_cos_deg(end));
            Ends {
                from: (c0, s0),
                to: (c1, s1),
                wide: crate::geom::sweep(start, end) > 180.0,
                p0: (cx + r * c0, cy - r * s0),
                p1: (cx + r * c1, cy - r * s1),
            }
        });
        let start_rad = sweep.map_or(0.0, |(start, _)| start.to_radians());
        let turn = sweep.map_or(std::f64::consts::TAU, |(start, end)| crate::geom::sweep(start, end).to_radians());
        let length = r * turn;

        // The pixels that can be touched: the box around the arc, inside the clip.
        let (mut x_lo, mut x_hi, mut y_lo, mut y_hi) = (cx - outer, cx + outer, cy - outer, cy + outer);
        if let Some((start, end)) = sweep {
            let at = |deg: f64| Point::ORIGIN.polar(r, deg);
            let b = arc_bounds(Point::ORIGIN, r, start, end, at(start), at(end));
            (x_lo, x_hi) = (cx + b.min.x - reach, cx + b.max.x + reach);
            (y_lo, y_hi) = (cy - b.max.y - reach, cy - b.min.y + reach);
        }
        let first_col = (x_lo.floor() as i32).max(self.clip.x0);
        let last_col = (x_hi.floor() as i32).min(self.clip.x1 - 1);
        let first_row = (y_lo.floor() as i32).max(self.clip.y0);
        let last_row = (y_hi.floor() as i32).min(self.clip.y1 - 1);

        let cross = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
        let coverage = |px: f64, py: f64| -> f64 {
            let (dx, dy) = (px - cx, py - cy);
            let v = (dx, -dy);
            let on_arc = match &ends {
                None => true,
                // Up to half a turn: left of the start and right of the end.
                Some(e) if !e.wide => cross(e.from, v) >= 0.0 && cross(v, e.to) >= 0.0,
                // More than half a turn: not in the gap from the end round to the start.
                Some(e) => !(cross(e.to, v) > 0.0 && cross(v, e.from) > 0.0),
            };
            let across = match &ends {
                Some(e) if !on_arc => {
                    // Past an end, the arc's nearest point is that end.
                    let d0 = (px - e.p0.0).hypot(py - e.p0.1);
                    let d1 = (px - e.p1.0).hypot(py - e.p1.1);
                    reach - d0.min(d1)
                }
                _ => reach - ((dx * dx + dy * dy).sqrt() - r).abs(),
            };
            match dash {
                Some(d) if across > 0.0 => {
                    let mut turned = (v.1.atan2(v.0) - start_rad).rem_euclid(std::f64::consts::TAU);
                    // Off the arc on the side of its start, the pattern is
                    // that of just before the start, not of most of a turn
                    // past the end, so that a dash another stroke brings up
                    // to this one is met.
                    if turned > turn && std::f64::consts::TAU - turned < turned - turn {
                        turned -= std::f64::consts::TAU;
                    }
                    across.min(d.inside(turned * r, length) + 0.5)
                }
                _ => across,
            }
        };

        // Row by row, only the pixels between the circles of radius
        // `inner` and `outer` are visited: one run across the top and bottom
        // of the circle, two runs (left and right side) in between.
        for y in first_row..=last_row {
            let off = (y as f64 + 0.5 - cy).abs();
            if off >= outer {
                continue;
            }
            // (a - b)(a + b) keeps its accuracy when the radius is huge.
            let far = ((outer - off) * (outer + off)).sqrt();
            let left = (cx - far - 0.5).floor().max(first_col as f64) as i32;
            let right = (cx + far + 0.5).floor().min(last_col as f64) as i32;
            let runs = if inner > off {
                let near = ((inner - off) * (inner + off)).sqrt();
                let gap_from = ((cx - near + 0.5).floor().min(last_col as f64) as i32).max(left - 1);
                let gap_to = ((cx + near - 0.5).floor().max(first_col as f64) as i32).max(gap_from + 1);
                [(left, gap_from), (gap_to, right)]
            } else {
                [(left, right), (0, -1)]
            };
            for (from, to) in runs {
                for x in from..=to {
                    self.blend(x, y, color, coverage(x as f64 + 0.5, y as f64 + 0.5));
                }
            }
        }
    }

    /// Draws `text` with its top left corner at `(x, y)`, each font pixel
    /// `scale` screen pixels square. Returns the x where the next character
    /// would start.
    pub fn text(&mut self, x: i32, y: i32, text: &str, color: u32, scale: i32) -> i32 {
        let mut pen = x;
        for c in text.chars() {
            let glyph = font::glyph(c);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..font::GLYPH_W {
                    if bits & (1 << (font::GLYPH_W - 1 - col)) != 0 {
                        self.fill_rect(
                            Rect::new(pen + col as i32 * scale, y + row as i32 * scale, scale, scale),
                            color,
                        );
                    }
                }
            }
            pen += font::ADVANCE as i32 * scale;
        }
        pen
    }
}

/// Width in pixels that `text` takes when drawn at `scale`.
pub fn text_width(text: &str, scale: i32) -> i32 {
    text.chars().count() as i32 * font::ADVANCE as i32 * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: u32 = 0xffffff;

    fn lit(c: &Canvas) -> Vec<(i32, i32)> {
        let mut v = Vec::new();
        for y in 0..c.h as i32 {
            for x in 0..c.w as i32 {
                if c.get(x, y) != 0 {
                    v.push((x, y));
                }
            }
        }
        v
    }

    #[test]
    fn fill_is_clipped_to_the_picture_and_the_clip() {
        let mut c = Canvas::new(10, 8);
        c.fill_rect(Rect::new(-5, -5, 8, 8), WHITE);
        assert_eq!(lit(&c).len(), 9);
        c.fill_rect(Rect::new(8, 6, 100, 100), WHITE);
        assert_eq!(lit(&c).len(), 9 + 4);
        c.fill_rect(Rect::new(5, 5, -3, -3), WHITE);
        assert_eq!(lit(&c).len(), 13);
        let mut c = Canvas::new(10, 8);
        c.set_clip(Rect::new(2, 2, 3, 3));
        c.fill_rect(Rect::new(0, 0, 10, 8), WHITE);
        c.line((0.0, 3.5), (10.0, 3.5), 1.0, WHITE, None);
        assert_eq!(lit(&c).len(), 9);
        c.clear_clip();
        c.hline(0, 10, 0, WHITE);
        assert_eq!(lit(&c).len(), 19);
        // what is nowhere in the picture changes nothing, however far off to
        // the right and on the last row too: the Y axis of a view whose
        // origin is a billion pixels away
        c.vline(1_000_000_000, 0, 8, WHITE);
        c.vline(-1_000_000_000, 0, 8, WHITE);
        c.hline(0, 10, 1_000_000_000, WHITE);
        c.fill_rect(Rect::new(500, 7, 3, 1), WHITE);
        c.tint_rect(Rect::new(500, 7, 3, 1), WHITE, 0.5);
        c.tint_rect(Rect::new(1_000_000_000, 0, 1, 8), WHITE, 0.5);
        assert_eq!(lit(&c).len(), 19);
    }

    #[test]
    fn horizontal_and_vertical_lines_are_one_sharp_pixel_wide() {
        let mut c = Canvas::new(20, 20);
        // anywhere inside row 7 lands on row 7 at full strength
        c.line((3.5, 7.9), (12.5, 7.9), 1.0, WHITE, None);
        let on = lit(&c);
        assert!(on.iter().all(|&(_, y)| y == 7), "{on:?}");
        for x in 3..=12 {
            assert_eq!(c.get(x, 7), WHITE, "x {x}");
        }
        assert_eq!(c.get(1, 7), 0);
        assert_eq!(c.get(14, 7), 0);

        let mut c = Canvas::new(20, 20);
        c.line((4.1, 15.5), (4.1, 2.5), 1.0, WHITE, None);
        let on = lit(&c);
        assert!(on.iter().all(|&(x, _)| x == 4), "{on:?}");
        for y in 2..=15 {
            assert_eq!(c.get(4, y), WHITE, "y {y}");
        }
    }

    #[test]
    fn a_diagonal_runs_through_its_pixels_and_no_others() {
        let mut c = Canvas::new(20, 20);
        c.line((2.5, 2.5), (15.5, 15.5), 1.0, WHITE, None);
        for i in 2..=15 {
            assert_eq!(c.get(i, i), WHITE, "{i}");
        }
        for (x, y) in lit(&c) {
            assert!((x - y).abs() <= 1, "stray pixel {x},{y}");
        }
        assert_eq!(c.get(18, 18), 0);
        // the same line drawn the other way lights the same pixels
        let mut d = Canvas::new(20, 20);
        d.line((15.5, 15.5), (2.5, 2.5), 1.0, WHITE, None);
        assert_eq!(c.px, d.px);
    }

    #[test]
    fn shallow_and_steep_lines_have_the_same_weight() {
        let total = |a: (f64, f64), b: (f64, f64)| -> f64 {
            let mut c = Canvas::new(120, 120);
            c.line(a, b, 1.0, WHITE, None);
            c.px.iter().map(|p| (p & 0xff) as f64 / 255.0).sum()
        };
        // 100 px long each; lit area should be about length x width
        let flat = total((10.0, 10.3), (110.0, 10.3));
        let slanted = total((10.0, 10.0), (96.6, 60.0));
        let steep = total((10.0, 10.0), (36.0, 106.6));
        for (name, v) in [("flat", flat), ("slanted", slanted), ("steep", steep)] {
            assert!((v - 100.0).abs() < 6.0, "{name}: {v}");
        }
    }

    #[test]
    fn far_away_endpoints_are_clipped_not_walked() {
        let mut c = Canvas::new(50, 50);
        let start = std::time::Instant::now();
        c.line((-1e12, -1e12), (1e12, 1e12), 1.0, WHITE, None);
        c.line((-3e9, 20.5), (4e9, 20.5), 1.0, WHITE, None);
        c.line((1e9, 0.0), (1e9, 50.0), 1.0, WHITE, None);
        c.line((f64::NAN, 0.0), (10.0, 10.0), 1.0, WHITE, None);
        assert!(start.elapsed().as_secs_f64() < 1.0);
        for i in 0..50 {
            assert_eq!(c.get(i, i), WHITE, "{i}");
            assert_eq!(c.get(i, 20), WHITE, "{i}");
        }
        assert_eq!(c.get(49, 0), 0);
    }

    #[test]
    fn dashes_leave_gaps() {
        let mut c = Canvas::new(40, 5);
        c.line((0.0, 2.5), (40.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0)));
        let row: String = (0..40).map(|x| if c.get(x, 2) != 0 { '#' } else { '.' }).collect();
        assert_eq!(row, "######....######....######....######....");
    }

    /// Row `y` of the picture from the left edge: `#` for a lit pixel.
    fn row(c: &Canvas, y: i32) -> String {
        (0..c.w as i32).map(|x| if c.get(x, y) != 0 { '#' } else { '.' }).collect()
    }

    #[test]
    fn a_pattern_of_long_and_short_dashes_repeats() {
        let mut c = Canvas::new(40, 5);
        let dash = Dash::of(&[8.0, 2.0, 2.0, 2.0], 1.0);
        assert_eq!(dash.period(), 14.0);
        c.line((0.0, 2.5), (40.0, 2.5), 1.0, WHITE, Some(dash));
        assert_eq!(row(&c, 2), "########..##..########..##..########..##");
        // twice the size
        let mut c = Canvas::new(40, 5);
        c.line((0.0, 2.5), (40.0, 2.5), 1.0, WHITE, Some(Dash::of(&[8.0, 2.0, 2.0, 2.0], 2.0)));
        assert_eq!(row(&c, 2), "################....####....############");
        // how far inside a dash a point is: half its length in the middle, less than nothing in a gap
        assert_eq!(dash.inside(4.0, 40.0), 4.0);
        assert_eq!(dash.inside(9.0, 40.0), -1.0);
        assert_eq!(dash.inside(11.0, 40.0), 1.0);
        assert_eq!(dash.inside(13.5, 40.0), -0.5);
        assert_eq!(dash.inside(14.0 + 4.0, 40.0), 4.0);
        assert_eq!(dash.inside(-1.0, 40.0), -1.0);
    }

    #[test]
    fn a_stroke_takes_the_pattern_up_part_way_through_or_from_its_far_end() {
        // 5 pixels into dashes of 6 and gaps of 4: one more pixel of the first dash, then the gap
        let mut c = Canvas::new(25, 5);
        c.line((0.0, 2.5), (25.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0).from(5.0)));
        assert_eq!(row(&c, 2), "#....######....######....");
        // two strokes end to end with the second begun where the first left off are one
        // stroke: no dash is cut short or begun again at the join
        let mut whole = Canvas::new(40, 5);
        whole.line((0.0, 2.5), (40.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0)));
        let mut parts = Canvas::new(40, 5);
        parts.line((0.0, 2.5), (13.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0)));
        parts.line((13.0, 2.5), (40.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0).from(13.0)));
        assert_eq!(row(&parts, 2), row(&whole, 2));
        assert_eq!(row(&parts, 2), "######....######....######....######....");
        // measured from the far end: the last 6 pixels are a dash
        let mut c = Canvas::new(25, 5);
        c.line((0.0, 2.5), (25.0, 2.5), 1.0, WHITE, Some(Dash::even(6.0, 4.0).backwards(true)));
        assert_eq!(row(&c, 2), "#####....######....######");
    }

    #[test]
    fn dashes_are_laid_along_an_arc_from_its_start_or_back_from_its_end() {
        // A quarter circle of radius 40 is 62.83 long: dashes and gaps of a tenth of that
        // each, so it begins with a dash and ends with a gap, or the other way about.
        let part = 40.0 * std::f64::consts::FRAC_PI_2 / 10.0;
        let lit_at = |c: &Canvas, deg: f64| {
            let (sin, cos) = deg.to_radians().sin_cos();
            c.get((50.5 + 40.0 * cos).floor() as i32, (50.5 - 40.0 * sin).floor() as i32) != 0
        };
        let mut c = Canvas::new(100, 100);
        c.arc((50.5, 50.5), 40.0, Some((0.0, 90.0)), 1.0, WHITE, Some(Dash::even(part, part)));
        let mut back = Canvas::new(100, 100);
        back.arc((50.5, 50.5), 40.0, Some((0.0, 90.0)), 1.0, WHITE, Some(Dash::even(part, part).backwards(true)));
        for tenth in 0..10 {
            // the middle of each tenth of the arc
            let deg = 9.0 * tenth as f64 + 4.5;
            assert_eq!(lit_at(&c, deg), tenth % 2 == 0, "{deg}");
            assert_eq!(lit_at(&back, deg), tenth % 2 == 1, "{deg} from the end");
        }
    }

    #[test]
    fn round_the_start_of_an_arc_the_pattern_is_that_of_just_before_it() {
        // A wide arc that starts at 0 degrees and goes up: its round end
        // reaches 3 pixels below the start, at 70.5,50.5.
        let below = |dash: Dash| {
            let mut c = Canvas::new(100, 100);
            c.arc((50.5, 50.5), 20.0, Some((0.0, 90.0)), 5.0, WHITE, Some(dash));
            (c.get(70, 52), c.get(70, 48))
        };
        // begun at the beginning of a dash, the arc is cut square at its start
        assert_eq!(below(Dash::even(10.0, 10.0)), (0, WHITE));
        // begun half way along a dash, the dash is there before the start too
        assert_eq!(below(Dash::even(10.0, 10.0).from(5.0)), (WHITE, WHITE));
        // and begun in a gap, nothing is
        assert_eq!(below(Dash::even(10.0, 10.0).from(13.0)), (0, 0));
    }

    #[test]
    fn circle_is_a_thin_ring_at_its_radius() {
        let mut c = Canvas::new(60, 60);
        c.arc((30.5, 30.5), 20.0, None, 1.0, WHITE, None);
        // full strength where pixel centres are exactly on it
        for (x, y) in [(50, 30), (10, 30), (30, 50), (30, 10), (42, 46), (18, 14), (46, 18)] {
            assert_eq!(c.get(x, y), WHITE, "{x},{y}");
        }
        // nothing further than a pixel from the radius, inside or outside
        for (x, y) in lit(&c) {
            let d = (x as f64 - 30.0).hypot(y as f64 - 30.0);
            assert!((d - 20.0).abs() < 1.0, "stray pixel {x},{y}");
        }
        // the lit area is the circumference times the width
        let total: f64 = c.px.iter().map(|p| (p & 0xff) as f64 / 255.0).sum();
        assert!((total - 2.0 * std::f64::consts::PI * 20.0).abs() < 3.0, "{total}");
    }

    #[test]
    fn circles_of_any_size_draw_each_pixel_once() {
        for r in [0.0, 0.3, 0.5, 0.75, 1.0, 1.4, 2.0, 2.5, 3.3, 7.9, 11.0] {
            for (cx, cy) in [(20.5, 20.5), (20.0, 20.0), (20.3, 19.8)] {
                let mut once = Canvas::new(40, 40);
                once.arc((cx, cy), r, None, 1.0, WHITE, None);
                // every pixel shows exactly its own coverage: drawn twice it would be brighter
                for y in 0..40 {
                    for x in 0..40 {
                        let d = (x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy);
                        let want = mix(0, WHITE, 1.0 - (d - r).abs());
                        assert_eq!(once.get(x, y), want, "r {r} centre {cx},{cy} pixel {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn arc_covers_only_its_sweep_counterclockwise_with_y_up() {
        let on = |c: &Canvas, deg: f64| {
            let (s, co) = sin_cos_deg(deg);
            c.get((30.5 + 20.0 * co).floor() as i32, (30.5 - 20.0 * s).floor() as i32) != 0
        };
        // a quarter from 0 to 90 degrees: the upper right of the picture
        let mut c = Canvas::new(60, 60);
        c.arc((30.5, 30.5), 20.0, Some((0.0, 90.0)), 1.0, WHITE, None);
        assert_eq!(c.get(50, 30), WHITE);
        assert_eq!(c.get(30, 10), WHITE);
        for deg in [0.0, 20.0, 45.0, 70.0, 90.0] {
            assert!(on(&c, deg), "{deg}");
        }
        for deg in [100.0, 135.0, 180.0, 225.0, 270.0, 315.0, 350.0] {
            assert!(!on(&c, deg), "{deg}");
        }
        assert!(lit(&c).iter().all(|&(x, y)| x >= 29 && y <= 31), "{:?}", lit(&c));

        // three quarters from 90 round to 0: everything but the upper right
        let mut c = Canvas::new(60, 60);
        c.arc((30.5, 30.5), 20.0, Some((90.0, 0.0)), 1.0, WHITE, None);
        for deg in [90.0, 135.0, 180.0, 225.0, 270.0, 315.0, 0.0] {
            assert!(on(&c, deg), "{deg}");
        }
        for deg in [10.0, 45.0, 80.0] {
            assert!(!on(&c, deg), "{deg}");
        }

        // exactly half, across the 0 direction: the right half
        let mut c = Canvas::new(60, 60);
        c.arc((30.5, 30.5), 20.0, Some((270.0, 90.0)), 1.0, WHITE, None);
        assert!(on(&c, 0.0) && on(&c, 300.0) && on(&c, 60.0) && !on(&c, 180.0) && !on(&c, 120.0));
        assert!(lit(&c).iter().all(|&(x, _)| x >= 29));
    }

    #[test]
    fn the_quarters_of_a_circle_add_up_to_the_circle() {
        let mut whole = Canvas::new(60, 60);
        whole.arc((30.2, 29.7), 21.3, None, 1.0, WHITE, None);
        let mut parts = Canvas::new(60, 60);
        for start in [10.0, 100.0, 190.0, 280.0] {
            parts.arc((30.2, 29.7), 21.3, Some((start, start + 90.0)), 1.0, WHITE, None);
        }
        let differing = whole.px.iter().zip(&parts.px).filter(|(a, b)| a != b).count();
        // only the pixels at the four joins, where two ends overlap, may differ
        assert!(differing <= 16, "{differing}");
        let lit_whole = whole.px.iter().filter(|&&p| p != 0).count();
        let lit_parts = parts.px.iter().filter(|&&p| p != 0).count();
        assert!(lit_whole > 250 && lit_whole.abs_diff(lit_parts) <= 8);
    }

    #[test]
    fn huge_and_far_circles_cost_little_and_stay_accurate() {
        let mut c = Canvas::new(200, 100);
        let start = std::time::Instant::now();
        // the top of a circle of radius a billion pixels crosses row 50
        c.arc((100.0, 50.5 + 1e9), 1e9, None, 1.0, WHITE, None);
        for x in 0..200 {
            assert_eq!(c.get(x, 50), WHITE, "x {x}");
        }
        assert!(lit(&c).iter().all(|&(_, y)| y == 50));
        // circles that do not reach the picture at all
        c.arc((1e12, 1e12), 5e11, None, 1.0, WHITE, None);
        c.arc((100.0, 50.0), 1e7, None, 1.0, WHITE, None);
        c.arc((100.0, 50.0), 1e7, Some((0.0, 359.0)), 1.0, WHITE, None);
        c.arc((f64::NAN, 0.0), 5.0, None, 1.0, WHITE, None);
        c.arc((10.0, 10.0), f64::INFINITY, None, 1.0, WHITE, None);
        c.arc((10.0, 10.0), -3.0, None, 1.0, WHITE, None);
        assert!(lit(&c).iter().all(|&(_, y)| y == 50));
        assert!(start.elapsed().as_secs_f64() < 1.0);
    }

    #[test]
    fn circle_respects_the_clip_and_dashes_leave_gaps() {
        let mut c = Canvas::new(60, 60);
        c.set_clip(Rect::new(30, 0, 30, 30));
        c.arc((30.5, 30.5), 20.0, None, 1.0, WHITE, None);
        assert!(!lit(&c).is_empty());
        assert!(lit(&c).iter().all(|&(x, y)| x >= 30 && y < 30));

        let mut solid = Canvas::new(60, 60);
        solid.arc((30.5, 30.5), 20.0, None, 1.0, WHITE, None);
        let mut dashed = Canvas::new(60, 60);
        dashed.arc((30.5, 30.5), 20.0, None, 1.0, WHITE, Some(Dash::even(6.0, 4.0)));
        let sum = |c: &Canvas| c.px.iter().map(|p| (p & 0xff) as f64 / 255.0).sum::<f64>();
        let share = sum(&dashed) / sum(&solid);
        assert!((share - 0.6).abs() < 0.08, "{share}");
        for (x, y) in lit(&dashed) {
            assert_ne!(solid.get(x, y), 0);
        }
    }

    #[test]
    fn text_is_drawn_from_the_font_at_any_scale() {
        let mut c = Canvas::new(40, 20);
        let end = c.text(1, 1, "L.", WHITE, 2);
        assert_eq!(end, 1 + 2 * 12);
        assert_eq!(text_width("L.", 2), 24);
        // L: left stroke rows 0..7, foot along the bottom row
        assert_eq!(c.get(1, 1), WHITE);
        assert_eq!(c.get(2, 2), WHITE);
        assert_eq!(c.get(3, 1), 0);
        assert_eq!(c.get(10, 13), WHITE);
        assert_eq!(c.get(10, 11), 0);
        // the full stop sits on the baseline of the next cell
        assert_eq!(c.get(13 + 2, 1 + 12), WHITE);
        assert_eq!(c.get(13 + 2, 1 + 8), 0);
    }

    #[test]
    fn mixing_colours() {
        assert_eq!(mix(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(mix(0x102030, 0xffffff, 0.0), 0x102030);
        assert_eq!(mix(0x000000, 0xff8000, 0.5), 0x7f4000);
    }
}
