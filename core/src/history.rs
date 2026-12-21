use crate::model::Annotation;

#[derive(Default)]
pub struct History {
    past: Vec<Vec<Annotation>>,
    future: Vec<Vec<Annotation>>,
    current: Vec<Annotation>,
}

impl History {
    pub fn state(&self) -> &[Annotation] {
        &self.current
    }

    pub fn push(&mut self, next: Vec<Annotation>) {
        self.past.push(std::mem::replace(&mut self.current, next));
        self.future.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub fn undo(&mut self) -> &[Annotation] {
        if let Some(prev) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.current, prev));
        }
        &self.current
    }

    pub fn redo(&mut self) -> &[Annotation] {
        if let Some(next) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.current, next));
        }
        &self.current
    }
}
