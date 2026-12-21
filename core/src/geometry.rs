#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn normalize_box(x: f64, y: f64, w: f64, h: f64) -> Box2 {
    Box2 {
        x: if w < 0.0 { x + w } else { x },
        y: if h < 0.0 { y + h } else { y },
        w: w.abs(),
        h: h.abs(),
    }
}

pub fn dist_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return (p.x - a.x).hypot(p.y - a.y);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// Scale that fits an image inside the container without upscaling small images.
pub fn fit_scale(width: u32, height: u32, container_w: f64, container_h: f64) -> f64 {
    if width == 0 || height == 0 {
        return 1.0;
    }
    1f64.min(container_w / width as f64).min(container_h / height as f64)
}
