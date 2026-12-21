use rune::tok::TextStyle;
use rune::{
    canvas, col, el, row, text, text_input, BlendMode, Color, Cursor, Cx, El, LineCap, Phase, Shape, Tx,
};
use shotmark_core::color::{outline_color, Rgb};
use shotmark_core::geometry::{normalize_box, Point};
use shotmark_core::model::{Annotation, Shape as Ann, Tool, HIGHLIGHT_WIDTH_FACTOR};
use shotmark_core::sketch::{arrow_label_anchor, curved_arrow, hash_seed, marker_loop_points, HAlign, VAlign};

use crate::actions::{self, EXPORT_KEY};
use crate::state::{EditTarget, ExportFormat, Zoom, REPLACE_PROMPT};
use crate::{Popup, Shot};

fn bar() -> Color {
    Color::srgb(0x2b2d31)
}
fn bg() -> Color {
    Color::srgb(0x1e1f22)
}
fn fg() -> Color {
    Color::srgb(0xe6e6e6)
}
fn hover() -> Color {
    Color::srgba(0xffffff14)
}
fn accent() -> Color {
    Color::srgb(0x3b82f6)
}
fn sep() -> Color {
    Color::srgba(0xffffff1f)
}
const LABEL: TextStyle = TextStyle::new(13.0, 500.0);
const PRESETS: [u32; 9] = [0xffeb3b, 0xb2ff59, 0xff80ab, 0xffab40, 0x40c4ff, 0xff0000, 0x2962ff, 0x000000, 0xffffff];
const WIDTH_RANGE: (f64, f64) = (1.0, 12.0);
const FONT_RANGE: (f64, f64) = (8.0, 96.0);
const LABEL_BOX: f32 = 4000.0;

fn color(c: Rgb) -> Color {
    Color::srgb_u8(c.r, c.g, c.b)
}

fn icon(paths: &[&str]) -> El {
    let shape = paths.iter().fold(Shape::new(), |s, d| s.stroke_svg(d, 2.0, LineCap::Round, fg()));
    canvas(shape).size(24.0, 24.0).scale(0.8)
}

const ICON_ARROW: &[&str] = &["M7 17L17 7", "M8 7H17V16"];
const ICON_ELLIPSE: &[&str] = &["M3.5 12a8.5 6.5 0 1 0 17 0a8.5 6.5 0 1 0 -17 0"];
const ICON_TEXT: &[&str] = &["M5 7V5H19V7", "M12 5V19", "M9 19H15"];
const ICON_HIGHLIGHT: &[&str] = &["M12 8l4 4-6 6H6v-4z", "M12 8l3-3 4 4-3 3", "M4 21H20"];
const ICON_UNDO: &[&str] = &["M9 14L4 9L9 4", "M4 9h10a6 6 0 0 1 0 12h-3"];
const ICON_REDO: &[&str] = &["M15 14L20 9L15 4", "M20 9H10a6 6 0 0 0 0 12h3"];
const ICON_PASTE: &[&str] = &["M9 3h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z", "M16 5h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h2"];
const ICON_OPEN: &[&str] = &["M3 7a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"];
const ICON_COPY: &[&str] = &["M11 9h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z", "M5 15V5a2 2 0 0 1 2-2h10"];
const ICON_SAVE: &[&str] = &["M12 3v12", "M7 10L12 15L17 10", "M5 20h14"];

fn tool_icon(t: Tool) -> &'static [&'static str] {
    match t {
        Tool::Arrow => ICON_ARROW,
        Tool::Ellipse => ICON_ELLIPSE,
        Tool::Text => ICON_TEXT,
        Tool::Highlight => ICON_HIGHLIGHT,
    }
}

fn icon_button(key: &'static str, label: &'static str, paths: &[&str], on: bool) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(label)
        .size(36.0, 36.0)
        .center()
        .radius(6.0)
        .fill(if on { accent() } else { Color::TRANSPARENT })
        .hover(hover())
        .cursor(Cursor::Pointer)
        .child(icon(paths))
}

fn divider() -> El {
    el().size(1.0, 24.0).fill(sep())
}

fn tools(s: &Shot) -> El {
    Tool::ALL.iter().fold(row().gap(4.0).items_center(), |r, &t| {
        r.child(
            icon_button(tool_key(t), t.label(), tool_icon(t), s.ed.tool == t)
                .checked(s.ed.tool == t)
                .on_press(move |s: &mut Shot| s.ed.select_tool(t)),
        )
    })
}

fn tool_key(t: Tool) -> &'static str {
    match t {
        Tool::Arrow => "tool-arrow",
        Tool::Ellipse => "tool-ellipse",
        Tool::Text => "tool-text",
        Tool::Highlight => "tool-highlight",
    }
}

fn swatch(key: String, c: Rgb, size: f32, current: bool) -> El {
    el().key(key)
        .role("button")
        .label(format!("顏色 {}", c.to_hex()))
        .size(size, size)
        .radius(4.0)
        .fill(color(c))
        .border(if current { 2.0 } else { 1.0 }, if current { accent() } else { sep() })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut Shot| {
            s.ed.style.color = c;
            s.hex = rune::TextEdit::new(c.to_hex());
        })
}

fn stepper(key: &'static str, label: &'static str, value: f64, range: (f64, f64), step: f64, set: fn(&mut Shot, f64)) -> El {
    let button = |k: &'static str, glyph: &'static str, delta: f64| {
        el().key(k)
            .role("button")
            .label(format!("{label}{glyph}"))
            .size(22.0, 26.0)
            .center()
            .radius(4.0)
            .hover(hover())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut Shot| set(s, (value + delta).clamp(range.0, range.1)))
            .child(text(glyph).font(LABEL).color(fg()))
    };
    row().key(key)
        .label(label)
        .help(label)
        .items_center()
        .gap(2.0)
        .child(button(if key == "width" { "width-dec" } else { "font-dec" }, "−", -step))
        .child(text(format!("{value:.0}")).font(LABEL).color(fg()).min_w(22.0))
        .child(button(if key == "width" { "width-inc" } else { "font-inc" }, "+", step))
}

fn properties(s: &Shot) -> El {
    let current = s.ed.style.color;
    let presets = PRESETS.iter().enumerate().fold(row().gap(4.0).items_center(), |r, (i, &hex)| {
        let c = Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        r.child(swatch(format!("preset-{i}"), c, 18.0, c == current))
    });
    let hex_field = text_input(&s.hex, LABEL)
        .key("color-hex")
        .label("顏色")
        .single_line()
        .w(72.0)
        .h(26.0)
        .align_y(rune::Align::Center)
        .px(6.0)
        .radius(4.0)
        .fill(hover())
        .color(fg())
        .on_edit(|s: &mut Shot| &mut s.hex)
        .on_submit(|s: &mut Shot, tx: &mut Tx| {
            if let Some(c) = Rgb::from_hex(s.hex.text.trim()) {
                s.ed.style.color = c;
            }
            tx.blur();
        });
    row().gap(8.0)
        .items_center()
        .child(el().size(28.0, 28.0).radius(5.0).fill(color(current)).border(1.0, sep()))
        .child(hex_field)
        .child(presets)
        .child(stepper("width", "線寬", s.ed.style.stroke_width, WIDTH_RANGE, 1.0, |s, v| s.ed.style.stroke_width = v))
        .child(stepper("font", "字級", s.ed.style.font_size, FONT_RANGE, 2.0, |s, v| s.ed.style.font_size = v))
}

fn zoom_label(z: Zoom) -> &'static str {
    Zoom::OPTIONS.iter().find(|(o, _)| *o == z).map_or("Fit", |(_, l)| *l)
}

fn chip(key: &'static str, label: &'static str, value: &str, popup: Popup) -> El {
    row().key(key)
        .role("button")
        .label(label)
        .help(label)
        .h(28.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .radius(4.0)
        .fill(hover())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut Shot| s.popup = if s.popup == Some(popup) { None } else { Some(popup) })
        .child(text(value.to_string()).font(LABEL).color(fg()))
        .child(text("▾").font(LABEL).color(fg()))
}

fn actions_bar(s: &Shot) -> El {
    let ed = &s.ed;
    row().gap(4.0)
        .items_center()
        .child(icon_button("undo", "復原", ICON_UNDO, false)
            .disabled(!ed.history.can_undo())
            .opacity(if ed.history.can_undo() { 1.0 } else { 0.35 })
            .on_press(|s: &mut Shot| s.ed.undo()))
        .child(icon_button("redo", "重做", ICON_REDO, false)
            .disabled(!ed.history.can_redo())
            .opacity(if ed.history.can_redo() { 1.0 } else { 0.35 })
            .on_press(|s: &mut Shot| s.ed.redo()))
        .child(icon_button("paste", "貼上剪貼簿", ICON_PASTE, false).on_press(actions::paste))
        .child(icon_button("open", "開啟檔案", ICON_OPEN, false).on_press(actions::open_file))
        .child(icon_button("copy", "複製成果", ICON_COPY, false).on_press(actions::copy))
        .child(icon_button("save", "存檔", ICON_SAVE, false).on_press(actions::save))
        .child(chip("format", "輸出格式", ed.format.ext(), Popup::Format))
}

fn toolbar(s: &Shot) -> El {
    row().key("toolbar")
        .w_full()
        .h(52.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .fill(bar())
        .child(tools(s))
        .child(divider())
        .child(properties(s))
        .child(divider())
        .child(chip("zoom", "縮放", zoom_label(s.ed.zoom), Popup::Zoom))
        .child(el().grow(1.0))
        .child(actions_bar(s))
}

fn menu(s: &Shot, popup: Popup) -> El {
    let item = |key: String, label: &'static str, on: bool, pick: Box<dyn Fn(&mut Shot)>| {
        row().key(key)
            .role("menuitem")
            .w_full()
            .h(28.0)
            .px(10.0)
            .items_center()
            .radius(4.0)
            .fill(if on { accent() } else { Color::TRANSPARENT })
            .hover(hover())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut Shot| {
                pick(s);
                s.popup = None;
            })
            .child(text(label).font(LABEL).color(fg()))
    };
    let (key, items): (&str, Vec<El>) = match popup {
        Popup::Zoom => (
            "zoom-menu",
            Zoom::OPTIONS
                .iter()
                .map(|&(z, label)| item(format!("zoom-{label}"), label, s.ed.zoom == z, Box::new(move |s| s.ed.zoom = z)))
                .collect(),
        ),
        Popup::Format => (
            "format-menu",
            [ExportFormat::Png, ExportFormat::Webp]
                .iter()
                .map(|&f| {
                    let label = if f == ExportFormat::Png { "PNG" } else { "WEBP" };
                    item(format!("format-{}", f.ext()), label, s.ed.format == f, Box::new(move |s| s.ed.format = f))
                })
                .collect(),
        ),
    };
    let anchor = if popup == Popup::Zoom { "zoom" } else { "format" };
    items
        .into_iter()
        .fold(col().key(key).role("menu").w(110.0).padding(4.0).gap(2.0).radius(6.0).fill(bar()).border(1.0, sep()), |c, i| c.child(i))
        .anchored(anchor, rune::Side::Bottom, rune::Align::Start, 4.0)
        .modal(true, |s: &mut Shot| s.popup = None)
}

fn annotation_layer(a: &Annotation, w: f32, h: f32, selected: bool) -> El {
    let c = color(a.color);
    let sw = a.stroke_width as f32;
    let full = |shape: Shape| canvas(shape).size(w, h).absolute(0.0, 0.0);
    let layer = match &a.shape {
        Ann::Arrow { x1, y1, x2, y2, label } => {
            let shape = curved_arrow(*x1, *y1, *x2, *y2, a.stroke_width).map_or(Shape::new(), |g| {
                let path = format!(
                    "M{x1} {y1}Q{} {} {x2} {y2}M{} {}L{x2} {y2}L{} {}",
                    g.control.x, g.control.y, g.head[0].x, g.head[0].y, g.head[1].x, g.head[1].y
                );
                Shape::new().stroke_svg(&path, sw, LineCap::Round, c)
            });
            let mut layer = el().size(w, h).absolute(0.0, 0.0).child(full(shape));
            if let Some(l) = label {
                let anchor = arrow_label_anchor(*x1, *y1, *x2, *y2, a.stroke_width, l.font_size);
                layer = layer.child(label_text(&l.text, anchor.x, anchor.y, anchor.align, anchor.baseline, l.font_size, a.color));
            }
            layer
        }
        Ann::Ellipse { x, y, w: bw, h: bh } => {
            let b = normalize_box(*x, *y, *bw, *bh);
            let pts: Vec<[f32; 2]> = marker_loop_points(b.x + b.w / 2.0, b.y + b.h / 2.0, b.w / 2.0, b.h / 2.0, hash_seed(&a.id.to_string()))
                .iter()
                .map(|p| [p.x as f32, p.y as f32])
                .collect();
            full(Shape::new().stroke(pts, sw, c))
        }
        Ann::Highlight { x1, y1, x2, y2 } => full(Shape::new().line(
            [*x1 as f32, *y1 as f32],
            [*x2 as f32, *y2 as f32],
            sw * HIGHLIGHT_WIDTH_FACTOR as f32,
            LineCap::Butt,
            c,
        ))
        .blend_mode(BlendMode::Multiply),
        Ann::Text { x, y, text: t, font_size } => {
            el().size(w, h).absolute(0.0, 0.0).child(label_text(t, *x, *y, HAlign::Left, VAlign::Top, *font_size, a.color))
        }
    };
    if selected { layer.opacity(0.75) } else { layer }
}

fn label_text(t: &str, x: f64, y: f64, align: HAlign, baseline: VAlign, font_size: f64, c: Rgb) -> El {
    let size = font_size as f32;
    let line = size * 1.25;
    let glyphs = text(t.to_string())
        .font(TextStyle::new(size, 400.0).lh(line))
        .color(color(c))
        .text_stroke((size * 0.14).max(2.0) / 2.0, color(outline_color(c)));
    let left = match align {
        HAlign::Left => x as f32,
        HAlign::Right => x as f32 - LABEL_BOX,
    };
    let top = match baseline {
        VAlign::Top => y as f32,
        VAlign::Bottom => y as f32 - line,
    };
    let holder = row().size(LABEL_BOX, line).items_start().absolute(left, top);
    match align {
        HAlign::Left => holder.child(glyphs),
        HAlign::Right => holder.justify_end().child(glyphs),
    }
}

fn editor_field(s: &Shot, scale: f32) -> Option<El> {
    let editing = s.ed.editing.as_ref()?;
    let at = editing.anchor();
    let size = (s.ed.style.font_size as f32 * scale).max(12.0);
    Some(
        text_input(&editing.edit, TextStyle::new(size, 400.0))
            .key("text-entry")
            .label("輸入文字")
            .placeholder("輸入文字，Enter 確定、Esc 取消", Color::srgba(0xffffff80))
            .single_line()
            .min_w(220.0)
            .px(4.0)
            .radius(3.0)
            .fill(Color::srgba(0x00000099))
            .border(1.0, accent())
            .color(color(s.ed.style.color))
            .absolute(at.x as f32 * scale, at.y as f32 * scale)
            .raise()
            .on_edit(|s: &mut Shot| &mut s.ed.editing.as_mut().expect("field mounted only while editing").edit)
            .on_submit(|s: &mut Shot, _: &mut Tx| s.ed.finish_editing(true))
            .on_input_key(|s: &mut Shot, ev, _| {
                if ev.key == rune::Key::Escape {
                    s.ed.finish_editing(false);
                    true
                } else {
                    false
                }
            }),
    )
}

fn paper(s: &Shot, key: &'static str, for_export: bool) -> Option<El> {
    let base = s.ed.base.as_ref()?;
    let (w, h) = (base.width as f32, base.height as f32);
    let labelling = s.ed.editing.as_ref().and_then(|e| match &e.target {
        EditTarget::ArrowLabel { arrow } => Some(arrow),
        EditTarget::NewText { .. } => None,
    });
    let in_progress = s.ed.draft.iter().chain(labelling).filter(|_| !for_export);
    let selected = if for_export { None } else { s.ed.selected };
    let layers = s.ed.annotations().iter().chain(in_progress).map(|a| annotation_layer(a, w, h, selected == Some(a.id)));
    let image = el().size(w, h).absolute(0.0, 0.0).pixels(&base.pixels);
    Some(layers.fold(el().key(key).size(w, h).clip_rounded(0.0).child(image), |p, l| p.child(l)))
}

fn stage(s: &Shot) -> El {
    let scale = s.ed.scale() as f32;
    let content = match paper(s, "paper", false) {
        Some(paper) => {
            let (w, h) = s.ed.base.as_ref().map_or((0.0, 0.0), |b| (b.width as f32, b.height as f32));
            let mut surface = el()
                .key("surface")
                .size(w * scale, h * scale)
                .cursor(if s.ed.tool == Tool::Text { Cursor::Text } else { Cursor::Crosshair })
                .child(paper.origin(0.0, 0.0).scale(scale).absolute(0.0, 0.0))
                .on_drag(move |s: &mut Shot, d, _| {
                    let p = Point { x: (d.x / scale) as f64, y: (d.y / scale) as f64 };
                    match d.phase {
                        Phase::Down => s.ed.pointer_down(p),
                        Phase::Move => s.ed.pointer_move(p),
                        Phase::Up => {
                            s.ed.pointer_move(p);
                            s.ed.pointer_up();
                        }
                    }
                });
            if let Some(field) = editor_field(s, scale) {
                surface = surface.child(field);
            }
            el().padding(16.0).child(surface)
        }
        None => col().gap(8.0).center().w_full().h_full().child(
            text("按 Ctrl+V 貼上截圖，或開啟圖片檔").font(TextStyle::new(16.0, 400.0)).color(Color::srgba(0xffffff80)),
        ),
    };
    el().key("stage")
        .w_full()
        .grow(1.0)
        .fill(bg())
        .scroll_xy()
        .on_layout(|s: &mut Shot, r: [f32; 4]| s.ed.viewport = ((r[2] - 32.0).max(1.0) as f64, (r[3] - 32.0).max(1.0) as f64))
        .child(content)
}

fn banner(s: &Shot) -> Option<El> {
    if s.ed.ask_replace {
        let button = |key: &'static str, label: &'static str, replace: bool| {
            row().key(key)
                .role("button")
                .h(28.0)
                .px(12.0)
                .items_center()
                .radius(4.0)
                .fill(if replace { accent() } else { hover() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut Shot| s.ed.answer_replace(replace))
                .child(text(label).font(LABEL).color(fg()))
        };
        return Some(
            row().key("replace-banner")
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .items_center()
                .fill(Color::srgb(0x3a3320))
                .child(text(REPLACE_PROMPT).font(LABEL).color(fg()).grow(1.0))
                .child(button("replace-yes", "取代", true))
                .child(button("replace-no", "保留目前的圖", false)),
        );
    }
    let notice = s.ed.notice.as_ref()?;
    Some(
        row().key("notice")
            .w_full()
            .px(12.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
            .fill(bar())
            .child(text(notice.clone()).font(LABEL).color(fg()).grow(1.0))
            .child(
                el().key("notice-close")
                    .role("button")
                    .label("關閉")
                    .px(6.0)
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut Shot| s.ed.notice = None)
                    .child(text("✕").font(LABEL).color(fg())),
            ),
    )
}

pub fn view(s: &Shot, _: &mut Cx<Shot>) -> El {
    let mut root = col().key("root").w_full().h_full().fill(bg()).lang("zh-Hant").child(toolbar(s));
    if let Some(b) = banner(s) {
        root = root.child(b);
    }
    root = root.child(stage(s));
    if let Some(p) = s.popup {
        root = root.child(menu(s, p));
    }
    if let Some(copy) = paper(s, EXPORT_KEY, true) {
        root = root.child(copy.absolute(0.0, 0.0).paint_order(-1));
    }
    root
}
