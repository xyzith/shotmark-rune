use rune::{Pixels, TextEdit};
use shotmark_core::geometry::{fit_scale, Point};
use shotmark_core::history::History;
use shotmark_core::model::{Annotation, ArrowLabel, Shape, Style, Tool};
use shotmark_core::selection::{delete_annotation, hit_test, move_annotation};

pub const HIT_TOLERANCE: f64 = 6.0;
pub const REPLACE_PROMPT: &str = "有新的截圖，要取代目前標註中的圖嗎？";
pub const NO_IMAGE_IN_CLIPBOARD: &str = "剪貼簿沒有圖片，請先複製一張圖或開啟檔案";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    Fit,
    Scale(f64),
}

impl Zoom {
    pub const OPTIONS: [(Zoom, &'static str); 7] = [
        (Zoom::Fit, "Fit"),
        (Zoom::Scale(0.5), "50%"),
        (Zoom::Scale(0.75), "75%"),
        (Zoom::Scale(1.0), "100%"),
        (Zoom::Scale(1.25), "125%"),
        (Zoom::Scale(1.5), "150%"),
        (Zoom::Scale(2.0), "200%"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExportFormat {
    #[default]
    Png,
    Webp,
}

impl ExportFormat {
    pub fn ext(self) -> &'static str {
        match self {
            ExportFormat::Png => "png",
            ExportFormat::Webp => "webp",
        }
    }
}

pub struct BaseImage {
    pub pixels: Pixels,
    pub width: u32,
    pub height: u32,
}

pub enum EditTarget {
    NewText { at: Point },
    ArrowLabel { arrow: Annotation },
}

pub struct TextEditing {
    pub target: EditTarget,
    pub edit: TextEdit,
}

impl TextEditing {
    pub fn anchor(&self) -> Point {
        match &self.target {
            EditTarget::NewText { at } => *at,
            EditTarget::ArrowLabel { arrow } => match arrow.shape {
                Shape::Arrow { x1, y1, .. } => Point { x: x1, y: y1 },
                _ => Point::default(),
            },
        }
    }
}

pub struct RawImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
pub struct Editor {
    pub base: Option<BaseImage>,
    pub history: History,
    pub tool: Tool,
    pub style: Style,
    pub zoom: Zoom,
    pub viewport: (f64, f64),
    pub format: ExportFormat,
    pub draft: Option<Annotation>,
    pub selected: Option<u64>,
    pub moving: Option<Vec<Annotation>>,
    pub drag_last: Option<Point>,
    pub editing: Option<TextEditing>,
    pub pending_capture: Option<RawImage>,
    pub ask_replace: bool,
    pub notice: Option<String>,
    next_id: u64,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom::Fit
    }
}

impl Editor {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn annotations(&self) -> &[Annotation] {
        self.moving.as_deref().unwrap_or(self.history.state())
    }

    pub fn scale(&self) -> f64 {
        match (self.zoom, &self.base) {
            (Zoom::Scale(k), _) => k,
            (Zoom::Fit, Some(b)) => fit_scale(b.width, b.height, self.viewport.0, self.viewport.1),
            (Zoom::Fit, None) => 1.0,
        }
    }

    pub fn load_base(&mut self, img: RawImage) {
        self.draft = None;
        self.drag_last = None;
        self.selected = None;
        self.moving = None;
        self.editing = None;
        self.notice = None;
        self.base = Some(BaseImage {
            pixels: Pixels::from_rgba(img.width, img.height, img.rgba),
            width: img.width,
            height: img.height,
        });
        self.history.push(Vec::new());
    }

    fn commit(&mut self, next: Vec<Annotation>) {
        self.history.push(next);
    }

    pub fn select_tool(&mut self, tool: Tool) {
        self.finish_editing(true);
        self.tool = tool;
        self.selected = None;
    }

    pub fn undo(&mut self) {
        self.history.undo();
    }

    pub fn redo(&mut self) {
        self.history.redo();
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            let next = delete_annotation(self.history.state(), id);
            self.commit(next);
        }
    }

    pub fn pointer_down(&mut self, p: Point) {
        self.finish_editing(true);
        if self.base.is_none() {
            return;
        }
        if self.tool == Tool::Text {
            self.editing = Some(TextEditing { target: EditTarget::NewText { at: p }, edit: focused_edit() });
            return;
        }
        if self.tool == Tool::Arrow
            && let Some(hit) = hit_test(self.history.state(), p, HIT_TOLERANCE)
        {
            self.selected = Some(hit.id);
            self.drag_last = Some(p);
            return;
        }
        self.selected = None;
        let id = self.new_id();
        self.draft = Some(self.tool.start(p, &self.style, id));
        self.drag_last = Some(p);
    }

    pub fn pointer_move(&mut self, p: Point) {
        let Some(last) = self.drag_last else { return };
        if let Some(id) = self.selected {
            let current = self.moving.take().unwrap_or_else(|| self.history.state().to_vec());
            let moved = current
                .into_iter()
                .map(|a| if a.id == id { move_annotation(&a, p.x - last.x, p.y - last.y) } else { a })
                .collect();
            self.moving = Some(moved);
            self.drag_last = Some(p);
        } else if let Some(draft) = &self.draft {
            self.draft = Some(self.tool.update(draft, p));
        }
    }

    pub fn pointer_up(&mut self) {
        if let Some(moved) = self.moving.take() {
            self.commit(moved);
        } else if let Some(draft) = self.draft.take() {
            match draft.shape {
                Shape::Arrow { x1, y1, x2, y2, .. } if x1 != x2 || y1 != y2 => {
                    self.editing =
                        Some(TextEditing { target: EditTarget::ArrowLabel { arrow: draft }, edit: focused_edit() });
                }
                _ => {
                    let mut next = self.history.state().to_vec();
                    next.push(draft);
                    self.commit(next);
                }
            }
        }
        self.drag_last = None;
    }

    /// Enter keeps the text; Esc drops it, but an arrow being labelled is still kept bare.
    pub fn finish_editing(&mut self, keep_text: bool) {
        let Some(editing) = self.editing.take() else { return };
        let text = if keep_text { editing.edit.text.trim().to_string() } else { String::new() };
        let finished = match editing.target {
            EditTarget::NewText { at } if !text.is_empty() => {
                let id = self.new_id();
                let mut a = Tool::Text.start(at, &self.style, id);
                if let Shape::Text { text: t, .. } = &mut a.shape {
                    *t = text;
                }
                Some(a)
            }
            EditTarget::NewText { .. } => None,
            EditTarget::ArrowLabel { mut arrow } => {
                if let Shape::Arrow { label, .. } = &mut arrow.shape
                    && !text.is_empty()
                {
                    *label = Some(ArrowLabel { text, font_size: self.style.font_size });
                }
                Some(arrow)
            }
        };
        if let Some(a) = finished {
            let mut next = self.history.state().to_vec();
            next.push(a);
            self.commit(next);
        }
    }

    pub fn has_work(&self) -> bool {
        !self.history.state().is_empty()
    }

    /// Consumes the capture either way so reopening never asks twice about the same shot.
    pub fn offer_capture(&mut self, img: RawImage) {
        if self.has_work() {
            self.pending_capture = Some(img);
            self.ask_replace = true;
        } else {
            self.load_base(img);
        }
    }

    pub fn answer_replace(&mut self, replace: bool) {
        self.ask_replace = false;
        if let Some(img) = self.pending_capture.take()
            && replace
        {
            self.load_base(img);
        }
    }
}

fn focused_edit() -> TextEdit {
    let mut edit = TextEdit::new("");
    edit.focused = true;
    edit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32) -> RawImage {
        RawImage { width: w, height: 10, rgba: vec![0; w as usize * 40] }
    }

    fn ready() -> Editor {
        let mut e = Editor::default();
        e.load_base(img(100));
        e
    }

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    fn drag(e: &mut Editor, from: Point, to: Point) {
        e.pointer_down(from);
        e.pointer_move(to);
        e.pointer_up();
    }

    #[test]
    fn ellipse_drag_commits_one_annotation() {
        let mut e = ready();
        e.select_tool(Tool::Ellipse);
        drag(&mut e, p(0.0, 0.0), p(40.0, 20.0));
        assert_eq!(e.history.state().len(), 1);
        assert!(matches!(e.history.state()[0].shape, Shape::Ellipse { w: 40.0, h: 20.0, .. }));
    }

    #[test]
    fn arrow_drag_asks_for_a_label_and_enter_attaches_it() {
        let mut e = ready();
        drag(&mut e, p(0.0, 0.0), p(50.0, 0.0));
        assert!(e.history.state().is_empty());
        e.editing.as_mut().unwrap().edit.text = "看這裡".into();
        e.finish_editing(true);
        match &e.history.state()[0].shape {
            Shape::Arrow { label: Some(l), .. } => assert_eq!(l.text, "看這裡"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn escaping_an_arrow_label_keeps_the_bare_arrow() {
        let mut e = ready();
        drag(&mut e, p(0.0, 0.0), p(50.0, 0.0));
        e.editing.as_mut().unwrap().edit.text = "x".into();
        e.finish_editing(false);
        assert!(matches!(e.history.state()[0].shape, Shape::Arrow { label: None, .. }));
    }

    #[test]
    fn zero_length_arrow_commits_without_asking() {
        let mut e = ready();
        drag(&mut e, p(5.0, 5.0), p(5.0, 5.0));
        assert!(e.editing.is_none());
        assert_eq!(e.history.state().len(), 1);
    }

    #[test]
    fn switching_tools_keeps_an_open_arrow_label() {
        let mut e = ready();
        drag(&mut e, p(0.0, 0.0), p(50.0, 0.0));
        e.editing.as_mut().unwrap().edit.text = "標籤".into();
        e.select_tool(Tool::Ellipse);
        assert!(e.editing.is_none());
        assert!(matches!(&e.history.state()[0].shape, Shape::Arrow { label: Some(l), .. } if l.text == "標籤"));
    }

    #[test]
    fn empty_text_is_discarded() {
        let mut e = ready();
        e.select_tool(Tool::Text);
        e.pointer_down(p(5.0, 5.0));
        e.editing.as_mut().unwrap().edit.text = "   ".into();
        e.finish_editing(true);
        assert!(e.history.state().is_empty());
    }

    #[test]
    fn dragging_with_arrow_tool_over_a_shape_moves_it_in_one_step() {
        let mut e = ready();
        e.select_tool(Tool::Ellipse);
        drag(&mut e, p(10.0, 10.0), p(50.0, 50.0));
        e.select_tool(Tool::Arrow);
        e.pointer_down(p(30.0, 30.0));
        e.pointer_move(p(35.0, 30.0));
        e.pointer_move(p(40.0, 30.0));
        e.pointer_up();
        assert!(matches!(e.history.state()[0].shape, Shape::Ellipse { x: 20.0, y: 10.0, .. }));
        e.undo();
        assert!(matches!(e.history.state()[0].shape, Shape::Ellipse { x: 10.0, .. }));
        e.delete_selected();
        assert!(e.history.state().is_empty());
    }

    #[test]
    fn plain_click_selects_without_a_history_entry() {
        let mut e = ready();
        e.select_tool(Tool::Ellipse);
        drag(&mut e, p(10.0, 10.0), p(50.0, 50.0));
        e.select_tool(Tool::Arrow);
        e.pointer_down(p(30.0, 30.0));
        e.pointer_up();
        assert_eq!(e.selected, Some(e.history.state()[0].id));
        e.undo();
        assert!(e.history.state().is_empty());
    }

    #[test]
    fn capture_replaces_directly_when_nothing_is_annotated() {
        let mut e = ready();
        e.offer_capture(img(200));
        assert!(!e.ask_replace);
        assert_eq!(e.base.as_ref().unwrap().width, 200);
    }

    #[test]
    fn declining_a_capture_keeps_work_and_consumes_it() {
        let mut e = ready();
        e.select_tool(Tool::Ellipse);
        drag(&mut e, p(0.0, 0.0), p(5.0, 5.0));
        e.offer_capture(img(200));
        assert!(e.ask_replace);
        e.answer_replace(false);
        assert_eq!(e.base.as_ref().unwrap().width, 100);
        assert!(e.pending_capture.is_none());
        assert_eq!(e.history.state().len(), 1);
    }

    #[test]
    fn accepting_a_capture_loads_it() {
        let mut e = ready();
        e.select_tool(Tool::Ellipse);
        drag(&mut e, p(0.0, 0.0), p(5.0, 5.0));
        e.offer_capture(img(200));
        e.answer_replace(true);
        assert_eq!(e.base.as_ref().unwrap().width, 200);
        assert!(e.history.state().is_empty());
    }

    #[test]
    fn fit_zoom_uses_viewport() {
        let mut e = Editor::default();
        e.load_base(RawImage { width: 2000, height: 1000, rgba: vec![0; 2000 * 1000 * 4] });
        e.viewport = (1000.0, 1000.0);
        assert_eq!(e.scale(), 0.5);
        e.zoom = Zoom::Scale(1.5);
        assert_eq!(e.scale(), 1.5);
    }
}
