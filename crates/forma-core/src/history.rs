//! Undo and redo. Each entry is a labelled snapshot of the scene. Repeated
//! edits with the same coalescing key (a drag, typing in one field) replace
//! the newest entry instead of piling up.

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    key: String,
    state: String,
}

#[derive(Debug, Clone)]
pub struct History {
    entries: Vec<Entry>,
    /// Index of the entry that matches the live scene.
    cursor: usize,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History { entries: Vec::new(), cursor: 0, limit: 200 }
    }
}

impl History {
    /// Record `state`. With a non-empty `key` equal to the newest entry's
    /// key, that entry is replaced.
    pub fn push(&mut self, label: &str, key: &str, state: &str) {
        if !self.entries.is_empty() {
            self.entries.truncate(self.cursor + 1);
            let top = self.entries.last_mut().unwrap();
            if top.state == state {
                return;
            }
            // The first entry is the baseline and is never coalesced away.
            if !key.is_empty() && top.key == key && self.cursor > 0 {
                top.state = state.to_string();
                top.label = label.to_string();
                return;
            }
        }
        self.entries.push(Entry { label: label.to_string(), key: key.to_string(), state: state.to_string() });
        if self.entries.len() > self.limit {
            self.entries.remove(0);
        }
        self.cursor = self.entries.len() - 1;
    }

    /// Stop coalescing into the newest entry (call when a drag ends).
    pub fn seal(&mut self) {
        if let Some(top) = self.entries.last_mut() {
            top.key.clear();
        }
    }

    pub fn undo(&mut self) -> Option<&str> {
        if self.cursor == 0 || self.entries.is_empty() {
            return None;
        }
        self.cursor -= 1;
        Some(&self.entries[self.cursor].state)
    }

    pub fn redo(&mut self) -> Option<&str> {
        if self.cursor + 1 >= self.entries.len() {
            return None;
        }
        self.cursor += 1;
        Some(&self.entries[self.cursor].state)
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0 && !self.entries.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Label of the change that undo would revert.
    pub fn undo_label(&self) -> Option<&str> {
        self.can_undo().then(|| self.entries[self.cursor].label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.can_redo().then(|| self.entries[self.cursor + 1].label.as_str())
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_stack() {
        let mut h = History::default();
        assert!(h.undo().is_none() && h.redo().is_none());
        h.push("Open", "", "s0");
        h.push("Draw rectangle", "", "s1");
        h.push("Extrude", "", "s2");
        assert_eq!(h.undo_label(), Some("Extrude"));
        assert_eq!(h.undo(), Some("s1"));
        assert_eq!(h.undo(), Some("s0"));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo_label(), Some("Draw rectangle"));
        assert_eq!(h.redo(), Some("s1"));
        assert_eq!(h.redo(), Some("s2"));
        assert_eq!(h.redo(), None);
    }

    #[test]
    fn a_new_change_drops_the_redo_tail() {
        let mut h = History::default();
        h.push("a", "", "s0");
        h.push("b", "", "s1");
        h.push("c", "", "s2");
        h.undo();
        h.undo();
        h.push("d", "", "s3");
        assert!(!h.can_redo());
        assert_eq!(h.undo(), Some("s0"));
    }

    #[test]
    fn drags_coalesce_until_sealed() {
        let mut h = History::default();
        h.push("Open", "", "h=0");
        for i in 1..=20 {
            h.push("Drag height", "drag:height", &format!("h={i}"));
        }
        assert_eq!(h.undo(), Some("h=0"));
        assert_eq!(h.redo(), Some("h=20"));
        h.seal();
        h.push("Drag height", "drag:height", "h=30");
        assert_eq!(h.undo(), Some("h=20"));
    }

    #[test]
    fn identical_state_is_not_recorded_and_baseline_survives() {
        let mut h = History::default();
        h.push("Open", "k", "s0");
        h.push("Same", "", "s0");
        assert!(!h.can_undo());
        // Same key as the baseline must not overwrite it.
        h.push("Edit", "k", "s1");
        assert_eq!(h.undo(), Some("s0"));
    }

    #[test]
    fn limit_drops_the_oldest() {
        let mut h = History { limit: 3, ..Default::default() };
        for i in 0..6 {
            h.push("x", "", &format!("s{i}"));
        }
        assert_eq!(h.undo(), Some("s4"));
        assert_eq!(h.undo(), Some("s3"));
        assert_eq!(h.undo(), None);
    }
}
