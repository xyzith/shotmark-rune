use shotmark_core::color::{outline_color, relative_luminance, Rgb};
use shotmark_core::geometry::{dist_to_segment, normalize_box, Box2, Point};
use shotmark_core::history::History;
use shotmark_core::model::{Annotation, Shape, Style, Tool};
use shotmark_core::selection::{delete_annotation, hit_test, move_annotation};
use shotmark_core::sketch::{
    arrow_label_anchor, curved_arrow, hash_seed, marker_loop_points, seeded_random, HAlign, VAlign,
};

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn style(color: &str, stroke_width: f64, font_size: f64) -> Style {
    Style { color: Rgb::from_hex(color).unwrap(), stroke_width, font_size }
}

fn ann(id: u64, stroke_width: f64, shape: Shape) -> Annotation {
    Annotation { id, color: Rgb::BLACK, stroke_width, shape }
}

#[test]
fn normalize_box_keeps_positive_and_flips_negative() {
    assert_eq!(normalize_box(10.0, 10.0, 20.0, 30.0), Box2 { x: 10.0, y: 10.0, w: 20.0, h: 30.0 });
    assert_eq!(normalize_box(50.0, 50.0, -20.0, -30.0), Box2 { x: 30.0, y: 20.0, w: 20.0, h: 30.0 });
}

#[test]
fn dist_to_segment_cases() {
    let (a, b) = (p(0.0, 0.0), p(10.0, 0.0));
    assert!(close(dist_to_segment(p(5.0, 0.0), a, b), 0.0));
    assert!(close(dist_to_segment(p(5.0, 4.0), a, b), 4.0));
    assert!(close(dist_to_segment(p(-3.0, 0.0), a, b), 3.0));
}

#[test]
fn luminance_extremes_and_ordering() {
    assert!(close(relative_luminance(Rgb::from_hex("#000000").unwrap()), 0.0));
    assert!(close(relative_luminance(Rgb::from_hex("#ffffff").unwrap()), 1.0));
    let r = relative_luminance(Rgb::from_hex("#ff0000").unwrap());
    let g = relative_luminance(Rgb::from_hex("#00ff00").unwrap());
    let b = relative_luminance(Rgb::from_hex("#0000ff").unwrap());
    assert!(g > r && r > b);
}

#[test]
fn outline_color_contrasts_with_text() {
    let o = |h: &str| outline_color(Rgb::from_hex(h).unwrap());
    assert_eq!(o("#ffffff"), Rgb::BLACK);
    assert_eq!(o("#000000"), Rgb::WHITE);
    assert_eq!(o("#ff0000"), Rgb::WHITE);
    assert_eq!(o("#ffeb3b"), Rgb::BLACK);
}

#[test]
fn rgb_hex_round_trip_and_rejects_garbage() {
    assert_eq!(Rgb::from_hex("#2962ff").unwrap().to_hex(), "#2962ff");
    assert!(Rgb::from_hex("2962ff").is_none());
    assert!(Rgb::from_hex("#zz0000").is_none());
}

fn ids(v: &[Annotation]) -> Vec<u64> {
    v.iter().map(|a| a.id).collect()
}

fn ellipse(id: u64) -> Annotation {
    ann(id, 1.0, Shape::Ellipse { x: 0.0, y: 0.0, w: 1.0, h: 1.0 })
}

#[test]
fn history_starts_empty() {
    let h = History::default();
    assert!(h.state().is_empty());
    assert!(!h.can_undo());
    assert!(!h.can_redo());
}

#[test]
fn history_push_then_undo_restores_previous() {
    let mut h = History::default();
    h.push(vec![ellipse(1)]);
    h.push(vec![ellipse(1), ellipse(2)]);
    assert_eq!(ids(h.state()), vec![1, 2]);
    assert_eq!(ids(h.undo()), vec![1]);
    assert_eq!(ids(h.undo()), Vec::<u64>::new());
    assert!(!h.can_undo());
}

#[test]
fn history_redo_replays_and_push_clears_redo() {
    let mut h = History::default();
    h.push(vec![ellipse(1)]);
    h.undo();
    assert_eq!(ids(h.redo()), vec![1]);
    h.undo();
    h.push(vec![ellipse(9)]);
    assert!(!h.can_redo());
    assert_eq!(ids(h.state()), vec![9]);
}

fn sel_box() -> Annotation {
    ann(1, 2.0, Shape::Ellipse { x: 10.0, y: 10.0, w: 40.0, h: 40.0 })
}
fn sel_arrow() -> Annotation {
    ann(2, 2.0, Shape::Arrow { x1: 0.0, y1: 0.0, x2: 100.0, y2: 0.0, label: None })
}
fn sel_highlight() -> Annotation {
    ann(3, 2.0, Shape::Highlight { x1: 0.0, y1: 20.0, x2: 100.0, y2: 20.0 })
}

#[test]
fn hit_test_cases() {
    let hit = |v: &[Annotation], x, y| hit_test(v, p(x, y), 6.0).map(|a| a.id);
    assert_eq!(hit(&[sel_box()], 30.0, 30.0), Some(1));
    assert_eq!(hit(&[sel_box()], 500.0, 500.0), None);
    assert_eq!(hit(&[sel_arrow()], 50.0, 2.0), Some(2));
    let mut top = sel_box();
    top.id = 7;
    assert_eq!(hit(&[sel_box(), top], 30.0, 30.0), Some(7));
    assert_eq!(hit(&[sel_highlight()], 50.0, 28.0), Some(3));
    assert_eq!(hit(&[sel_highlight()], 50.0, 45.0), None);
}

#[test]
fn hit_test_text_uses_estimated_width() {
    let t = ann(4, 3.0, Shape::Text { x: 10.0, y: 10.0, text: "abcd".into(), font_size: 20.0 });
    assert_eq!(hit_test(&[t.clone()], p(55.0, 25.0), 6.0).map(|a| a.id), Some(4));
    assert_eq!(hit_test(&[t], p(70.0, 25.0), 6.0), None);
}

#[test]
fn move_annotation_shifts_every_anchor() {
    match move_annotation(&sel_box(), 5.0, -3.0).shape {
        Shape::Ellipse { x, y, .. } => assert_eq!((x, y), (15.0, 7.0)),
        _ => unreachable!(),
    }
    match move_annotation(&sel_arrow(), 10.0, 10.0).shape {
        Shape::Arrow { x1, y1, x2, y2, .. } => assert_eq!((x1, y1, x2, y2), (10.0, 10.0, 110.0, 10.0)),
        _ => unreachable!(),
    }
    match move_annotation(&sel_highlight(), 10.0, 5.0).shape {
        Shape::Highlight { x1, y1, x2, y2 } => assert_eq!((x1, y1, x2, y2), (10.0, 25.0, 110.0, 25.0)),
        _ => unreachable!(),
    }
}

#[test]
fn delete_annotation_removes_by_id() {
    assert_eq!(ids(&delete_annotation(&[sel_box(), sel_arrow()], 1)), vec![2]);
}

#[test]
fn arrow_tool_start_collapses_and_update_moves_head() {
    let s = style("#ff0000", 3.0, 16.0);
    let a = Tool::Arrow.start(p(10.0, 20.0), &s, 1);
    assert_eq!(a.stroke_width, 3.0);
    assert_eq!(a.color, Rgb::from_hex("#ff0000").unwrap());
    assert!(matches!(a.shape, Shape::Arrow { x1: 10.0, y1: 20.0, x2: 10.0, y2: 20.0, label: None }));
    let b = Tool::Arrow.update(&a, p(50.0, 60.0));
    assert!(matches!(b.shape, Shape::Arrow { x1: 10.0, y1: 20.0, x2: 50.0, y2: 60.0, .. }));
}

#[test]
fn ellipse_tool_tracks_drag_size() {
    let s = style("#00ff00", 2.0, 16.0);
    let a = Tool::Ellipse.start(p(0.0, 0.0), &s, 1);
    let b = Tool::Ellipse.update(&a, p(40.0, 20.0));
    assert!(matches!(b.shape, Shape::Ellipse { x: 0.0, y: 0.0, w: 40.0, h: 20.0 }));
}

#[test]
fn highlight_tool_locks_to_dominant_axis() {
    let s = style("#0000ff", 4.0, 24.0);
    let a = Tool::Highlight.start(p(10.0, 20.0), &s, 1);
    assert!(matches!(a.shape, Shape::Highlight { x1: 10.0, y1: 20.0, x2: 10.0, y2: 20.0 }));
    let h = Tool::Highlight.update(&a, p(80.0, 35.0));
    assert!(matches!(h.shape, Shape::Highlight { x1: 10.0, y1: 20.0, x2: 80.0, y2: 20.0 }));
    let v = Tool::Highlight.update(&a, p(18.0, 90.0));
    assert!(matches!(v.shape, Shape::Highlight { x1: 10.0, y1: 20.0, x2: 10.0, y2: 90.0 }));
    let o = Tool::Highlight.start(p(0.0, 0.0), &s, 2);
    let tie = Tool::Highlight.update(&o, p(30.0, 30.0));
    assert!(matches!(tie.shape, Shape::Highlight { x2: 30.0, y2: 0.0, .. }));
}

#[test]
fn text_tool_starts_empty_and_ignores_drag() {
    let s = style("#0000ff", 4.0, 24.0);
    let a = Tool::Text.start(p(7.0, 8.0), &s, 1);
    assert_eq!(a.shape, Shape::Text { x: 7.0, y: 8.0, text: String::new(), font_size: 24.0 });
    assert_eq!(Tool::Text.update(&a, p(99.0, 99.0)), a);
}

#[test]
fn hash_seed_matches_js_fnv1a() {
    assert_eq!(hash_seed("abc"), 0x1a47e90b);
    assert_ne!(hash_seed("abc"), hash_seed("abd"));
}

#[test]
fn seeded_random_matches_js_mulberry32() {
    let mut r = seeded_random(123);
    let first = r();
    assert!(close(first, 0.7872516233474016));
    let mut a = seeded_random(123);
    let mut c = seeded_random(124);
    let seq_a: Vec<f64> = (0..3).map(|_| a()).collect();
    let seq_c: Vec<f64> = (0..3).map(|_| c()).collect();
    assert_ne!(seq_a, seq_c);
    assert!(seq_a.iter().all(|v| (0.0..1.0).contains(v)));
}

#[test]
fn marker_loop_is_open_flared_and_deterministic() {
    let (cx, cy, rx, ry) = (100.0, 80.0, 60.0, 40.0);
    let pts = marker_loop_points(cx, cy, rx, ry, hash_seed("e1"));
    assert!(pts.len() > 50);
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    assert!((last.x - first.x).hypot(last.y - first.y) > rx.min(ry) / 4.0);
    let max_norm = pts
        .iter()
        .map(|q| ((q.x - cx) / rx).powi(2) + ((q.y - cy) / ry).powi(2))
        .fold(f64::MIN, f64::max);
    assert!(max_norm > 1.05);
    assert_eq!(pts, marker_loop_points(cx, cy, rx, ry, hash_seed("e1")));
    assert_ne!(pts, marker_loop_points(cx, cy, rx, ry, hash_seed("e2")));
}

#[test]
fn curved_arrow_bows_left_and_handles_degenerate() {
    let r = curved_arrow(0.0, 0.0, 100.0, 0.0, 4.0).unwrap();
    assert!(r.control.y < 0.0);
    for h in r.head {
        assert!((h.x - 100.0).hypot(h.y) < 13.0);
    }
    assert!(curved_arrow(10.0, 10.0, 10.0, 10.0, 4.0).is_none());
}

fn label_arrow(x1: f64, y1: f64, x2: f64, y2: f64) -> (f64, f64, f64, f64, f64, f64) {
    (x1, y1, x2, y2, 3.0, 20.0)
}

#[test]
fn arrow_label_lands_beyond_the_tail() {
    let anchor = |t: (f64, f64, f64, f64, f64, f64)| arrow_label_anchor(t.0, t.1, t.2, t.3, t.4, t.5);
    let l = anchor(label_arrow(100.0, 50.0, 200.0, 50.0));
    assert_eq!((l.align, l.baseline), (HAlign::Right, VAlign::Top));
    assert!(l.x < 100.0);
    let l = anchor(label_arrow(200.0, 50.0, 100.0, 50.0));
    assert_eq!(l.align, HAlign::Left);
    assert!(l.x > 200.0);
    let l = anchor(label_arrow(100.0, 100.0, 160.0, 160.0));
    assert_eq!((l.align, l.baseline), (HAlign::Right, VAlign::Bottom));
    assert!(l.x < 100.0 && l.y < 100.0);
    let l = anchor(label_arrow(160.0, 160.0, 100.0, 100.0));
    assert_eq!((l.align, l.baseline), (HAlign::Left, VAlign::Top));
    assert!(l.x > 160.0 && l.y > 160.0);
}

#[test]
fn fit_scale_caps_at_one_and_shrinks_to_container() {
    use shotmark_core::geometry::fit_scale;
    assert_eq!(fit_scale(0, 0, 800.0, 600.0), 1.0);
    assert_eq!(fit_scale(400, 300, 800.0, 600.0), 1.0);
    assert!(close(fit_scale(1600, 600, 800.0, 600.0), 0.5));
}
