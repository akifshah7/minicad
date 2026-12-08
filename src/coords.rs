//! Typed point entry: `10,20` (absolute), `@5,0` (from the last point),
//! `@50<30` (length and angle from the last point), `50<30` (from the origin).

use crate::geom::{Point, sin_cos_deg};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointEntry {
    /// Measured from the last point instead of from the origin.
    pub relative: bool,
    pub offset: Point,
}

impl PointEntry {
    pub fn resolve(self, last: Point) -> Point {
        if self.relative {
            Point::new(last.x + self.offset.x, last.y + self.offset.y)
        } else {
            self.offset
        }
    }
}

pub fn number(text: &str) -> Option<f64> {
    // Rust's parser also takes "inf" and "nan"; a coordinate is digits only.
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) {
        return None;
    }
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Reads one point as typed, or returns `None` if the text is not a point.
pub fn parse_point(text: &str) -> Option<PointEntry> {
    let text = text.trim();
    let (relative, body) = match text.strip_prefix('@') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let offset = if let Some((len, angle)) = body.split_once('<') {
        let len = number(len.trim())?;
        let (sin, cos) = sin_cos_deg(number(angle.trim())?);
        Point::new(len * cos, len * sin)
    } else {
        let (x, y) = body.split_once(',')?;
        Point::new(number(x.trim())?, number(y.trim())?)
    };
    Some(PointEntry { relative, offset })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, last: Point) -> Option<Point> {
        parse_point(text).map(|e| e.resolve(last))
    }

    #[test]
    fn absolute() {
        let last = Point::new(100.0, 100.0);
        assert_eq!(at("10,20", last), Some(Point::new(10.0, 20.0)));
        assert_eq!(at("-1.5,.25", last), Some(Point::new(-1.5, 0.25)));
        assert_eq!(at(" 10 , 20 ", last), Some(Point::new(10.0, 20.0)));
        assert_eq!(at("1e3,+2", last), Some(Point::new(1000.0, 2.0)));
    }

    #[test]
    fn relative() {
        let last = Point::new(10.0, 20.0);
        assert_eq!(at("@5,0", last), Some(Point::new(15.0, 20.0)));
        assert_eq!(at("@-10,-20", last), Some(Point::ORIGIN));
    }

    #[test]
    fn polar() {
        let last = Point::new(10.0, 20.0);
        assert_eq!(at("@50<90", last), Some(Point::new(10.0, 70.0)));
        assert_eq!(at("@50<180", last), Some(Point::new(-40.0, 20.0)));
        assert_eq!(at("@50<-90", last), Some(Point::new(10.0, -30.0)));
        assert_eq!(at("50<0", last), Some(Point::new(50.0, 0.0)));
        let p = at("@50<30", Point::ORIGIN).unwrap();
        assert_eq!(p.y, 25.0);
        assert!((p.x - 43.30127018922193).abs() < 1e-12);
        let p = at("@10<45", Point::ORIGIN).unwrap();
        assert!((p.x - 7.0710678118654755).abs() < 1e-12 && (p.y - p.x).abs() < 1e-12);
    }

    #[test]
    fn not_points() {
        for text in [
            "", "line", "10", "10,", ",5", "10,20,30", "@", "@5", "5<", "<30", "a,b", "inf,0",
            "nan,nan", "1,2<3", "1<2<3", "@@1,2", "1e999,0", "1 2,3",
        ] {
            assert_eq!(parse_point(text), None, "{text:?}");
        }
    }
}
