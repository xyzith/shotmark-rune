use crate::color::Rgb;
use crate::geometry::Point;

pub const HIGHLIGHT_WIDTH_FACTOR: f64 = 4.0;
pub const DEFAULT_FONT_SIZE: f64 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ArrowLabel {
    pub text: String,
    pub font_size: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Arrow { x1: f64, y1: f64, x2: f64, y2: f64, label: Option<ArrowLabel> },
    Ellipse { x: f64, y: f64, w: f64, h: f64 },
    Text { x: f64, y: f64, text: String, font_size: f64 },
    Highlight { x1: f64, y1: f64, x2: f64, y2: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub id: u64,
    pub color: Rgb,
    pub stroke_width: f64,
    pub shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub color: Rgb,
    pub stroke_width: f64,
    pub font_size: f64,
}

impl Default for Style {
    fn default() -> Self {
        Style { color: Rgb::new(0xff, 0, 0), stroke_width: 3.0, font_size: DEFAULT_FONT_SIZE }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Arrow,
    Ellipse,
    Text,
    Highlight,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Arrow, Tool::Ellipse, Tool::Text, Tool::Highlight];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Arrow => "箭頭",
            Tool::Ellipse => "橢圓",
            Tool::Text => "文字",
            Tool::Highlight => "螢光筆",
        }
    }

    pub fn start(self, p: Point, style: &Style, id: u64) -> Annotation {
        let shape = match self {
            Tool::Arrow => Shape::Arrow { x1: p.x, y1: p.y, x2: p.x, y2: p.y, label: None },
            Tool::Ellipse => Shape::Ellipse { x: p.x, y: p.y, w: 0.0, h: 0.0 },
            Tool::Text => Shape::Text { x: p.x, y: p.y, text: String::new(), font_size: style.font_size },
            Tool::Highlight => Shape::Highlight { x1: p.x, y1: p.y, x2: p.x, y2: p.y },
        };
        Annotation { id, color: style.color, stroke_width: style.stroke_width, shape }
    }

    pub fn update(self, draft: &Annotation, p: Point) -> Annotation {
        let mut next = draft.clone();
        match &mut next.shape {
            Shape::Arrow { x2, y2, .. } => (*x2, *y2) = (p.x, p.y),
            Shape::Ellipse { x, y, w, h } => (*w, *h) = (p.x - *x, p.y - *y),
            Shape::Highlight { x1, y1, x2, y2 } => {
                let (dx, dy) = (p.x - *x1, p.y - *y1);
                (*x2, *y2) = if dx.abs() >= dy.abs() { (p.x, *y1) } else { (*x1, p.y) };
            }
            Shape::Text { .. } => {}
        }
        next
    }
}
