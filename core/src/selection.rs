use crate::geometry::{dist_to_segment, normalize_box, Point};
use crate::model::{Annotation, Shape, HIGHLIGHT_WIDTH_FACTOR};

const TEXT_WIDTH_PER_CHAR: f64 = 0.6;

pub fn hit_test(annotations: &[Annotation], p: Point, tol: f64) -> Option<&Annotation> {
    annotations.iter().rev().find(|a| hits(a, p, tol))
}

fn hits(a: &Annotation, p: Point, tol: f64) -> bool {
    match &a.shape {
        Shape::Ellipse { x, y, w, h } => {
            let b = normalize_box(*x, *y, *w, *h);
            p.x >= b.x - tol && p.x <= b.x + b.w + tol && p.y >= b.y - tol && p.y <= b.y + b.h + tol
        }
        Shape::Arrow { x1, y1, x2, y2, .. } => {
            dist_to_segment(p, Point { x: *x1, y: *y1 }, Point { x: *x2, y: *y2 }) <= tol + a.stroke_width
        }
        Shape::Highlight { x1, y1, x2, y2 } => {
            let reach = tol + a.stroke_width * HIGHLIGHT_WIDTH_FACTOR / 2.0;
            dist_to_segment(p, Point { x: *x1, y: *y1 }, Point { x: *x2, y: *y2 }) <= reach
        }
        Shape::Text { x, y, text, font_size } => {
            let w = text.chars().count() as f64 * font_size * TEXT_WIDTH_PER_CHAR;
            p.x >= x - tol && p.x <= x + w + tol && p.y >= y - tol && p.y <= y + font_size + tol
        }
    }
}

pub fn move_annotation(a: &Annotation, dx: f64, dy: f64) -> Annotation {
    let mut next = a.clone();
    match &mut next.shape {
        Shape::Arrow { x1, y1, x2, y2, .. } | Shape::Highlight { x1, y1, x2, y2 } => {
            *x1 += dx;
            *y1 += dy;
            *x2 += dx;
            *y2 += dy;
        }
        Shape::Ellipse { x, y, .. } | Shape::Text { x, y, .. } => {
            *x += dx;
            *y += dy;
        }
    }
    next
}

pub fn delete_annotation(annotations: &[Annotation], id: u64) -> Vec<Annotation> {
    annotations.iter().filter(|a| a.id != id).cloned().collect()
}
