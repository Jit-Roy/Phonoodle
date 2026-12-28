use crate::core::project::ProjectModel;

#[derive(Clone, Debug)]
struct UndoEntry {
    label: String,
    before: ProjectModel,
    after: ProjectModel,
}

#[derive(Clone, Debug, Default)]
pub struct UndoStack {
    entries: Vec<UndoEntry>,
    cursor: usize,
    max_entries: usize,
}

impl UndoStack {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            cursor: 0,
            max_entries: 128,
        }
    }

    pub fn push(&mut self, label: impl Into<String>, before: ProjectModel, after: ProjectModel) {
        if before == after {
            return;
        }
        self.entries.truncate(self.cursor);
        self.entries.push(UndoEntry {
            label: label.into(),
            before,
            after,
        });
        if self.entries.len() > self.max_entries {
            let drain = self.entries.len() - self.max_entries;
            self.entries.drain(0..drain);
        }
        self.cursor = self.entries.len();
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.cursor < self.entries.len()
    }

    #[must_use]
    pub fn undo_text(&self) -> Option<&str> {
        self.cursor
            .checked_sub(1)
            .and_then(|idx| self.entries.get(idx))
            .map(|e| e.label.as_str())
    }

    #[must_use]
    pub fn redo_text(&self) -> Option<&str> {
        self.entries.get(self.cursor).map(|e| e.label.as_str())
    }

    pub fn undo(&mut self) -> Option<ProjectModel> {
        if self.cursor == 0 {
            return None;
        }
        self.cursor -= 1;
        Some(self.entries[self.cursor].before.clone())
    }

    pub fn redo(&mut self) -> Option<ProjectModel> {
        if self.cursor >= self.entries.len() {
            return None;
        }
        let next = self.entries[self.cursor].after.clone();
        self.cursor += 1;
        Some(next)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }
}
