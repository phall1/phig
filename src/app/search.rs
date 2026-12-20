//! Literal search in the active semantic surface, independent of layout.

use super::{App, Effect, Focus, View};

impl App {
    pub(super) fn seek_match(&mut self, forward: bool, include_current: bool) -> Vec<Effect> {
        self.search_miss = false;
        self.search_pending = None;
        if self.search_query.is_empty() {
            return Vec::new();
        }
        let needle = self.search_query.to_lowercase();
        if self.view == View::Blob {
            return self.seek_blob_match(&needle, forward, include_current);
        }
        if self.diff_fullscreen {
            return self.seek_diff_match(&needle, forward, include_current);
        }
        if matches!(
            self.view,
            View::Refs | View::Status | View::Tree | View::Blame | View::Stash
        ) {
            return self.seek_inspect_match(&needle, forward, include_current);
        }
        if self.view == View::Log && self.focus == Focus::List {
            self.seek_history_match(&needle, forward, include_current)
        } else {
            self.seek_diff_match(&needle, forward, include_current)
        }
    }

    fn seek_inspect_match(
        &mut self,
        needle: &str,
        forward: bool,
        include_current: bool,
    ) -> Vec<Effect> {
        let index = search_indices(
            self.inspect.selected,
            self.active_len(),
            forward,
            include_current,
        )
        .find(|index| {
            self.inspect_search_text(*index)
                .to_lowercase()
                .contains(needle)
        });
        if let Some(index) = index {
            self.inspect.selected = index;
            return self.inspect_selection_effects();
        }
        self.search_miss = true;
        Vec::new()
    }

    fn seek_blob_match(
        &mut self,
        needle: &str,
        forward: bool,
        include_current: bool,
    ) -> Vec<Effect> {
        let lines = self.blob_lines();
        let index = search_indices(self.diff_scroll, lines.len(), forward, include_current)
            .find(|index| lines[*index].to_lowercase().contains(needle));
        drop(lines);
        match index {
            Some(index) => self.diff_scroll = index,
            None => self.search_miss = true,
        }
        Vec::new()
    }

    fn inspect_search_text(&self, index: usize) -> String {
        match self.view {
            View::Refs => self.inspect.refs.get(index).map(|item| {
                format!(
                    "{} {} {}",
                    item.short_name.display(),
                    item.full_name.display(),
                    item.subject
                )
            }),
            View::Status => self
                .inspect
                .status_entries()
                .get(index)
                .map(|item| item.path.display.clone()),
            View::Tree => self
                .inspect
                .tree
                .get(index)
                .map(|item| item.path.display.clone()),
            View::Blame => self
                .inspect
                .blame
                .get(index)
                .map(|item| format!("{} {} {}", item.author, item.summary, item.content)),
            View::Stash => self
                .inspect
                .stashes
                .get(index)
                .map(|item| format!("{} {}", item.selector, item.subject)),
            _ => None,
        }
        .unwrap_or_default()
    }

    fn seek_history_match(
        &mut self,
        needle: &str,
        forward: bool,
        include_current: bool,
    ) -> Vec<Effect> {
        if self.commits.is_empty() {
            return Vec::new();
        }
        let indices = search_indices(self.selected, self.commits.len(), forward, include_current);
        self.find_in_history(indices, needle, forward)
    }

    /// A pending search already exhausted the earlier pages for this query.
    pub(super) fn search_new_page(&mut self, start: usize, forward: bool) -> Vec<Effect> {
        let needle = self.search_query.to_lowercase();
        let page = start..self.commits.len();
        if forward {
            self.find_in_history(page, &needle, forward)
        } else {
            self.find_in_history(page.rev(), &needle, forward)
        }
    }

    fn find_in_history(
        &mut self,
        mut indices: impl Iterator<Item = usize>,
        needle: &str,
        forward: bool,
    ) -> Vec<Effect> {
        let index = indices.find(|index| {
            let commit = &self.commits[*index];
            format!(
                "{} {} {} {}",
                commit.id.hex, commit.subject, commit.author.name, commit.author.email
            )
            .to_lowercase()
            .contains(needle)
        });
        if let Some(index) = index {
            return self.select_index(index);
        }
        if !self.has_more {
            self.search_miss = true;
            return Vec::new();
        }
        self.search_pending = Some(forward);
        if self.history_loading {
            return Vec::new();
        }
        self.history_loading = true;
        self.history_error = None;
        vec![Effect::LoadHistory {
            offset: self.commits.len(),
            limit: self.history_page_size,
        }]
    }

    fn seek_diff_match(
        &mut self,
        needle: &str,
        forward: bool,
        include_current: bool,
    ) -> Vec<Effect> {
        let Some(diff) = self.active_diff() else {
            return Vec::new();
        };
        // Header lines the file banner replaces are not on screen; a hit
        // there would move nothing and highlight nothing.
        let patch = self.patch_index();
        let index = search_indices(self.diff_scroll, diff.lines.len(), forward, include_current)
            .filter(|index| patch.unified.is_drawn(*index))
            .find(|index| diff.lines[*index].text.to_lowercase().contains(needle));
        drop(patch);
        match index {
            Some(index) => {
                if diff.lines[index].kind == crate::domain::DiffLineKind::Context {
                    self.diff_changes_only = false;
                }
                self.diff_scroll = index;
            }
            None => self.search_miss = true,
        }
        Vec::new()
    }
}

fn search_indices(
    start: usize,
    len: usize,
    forward: bool,
    include_current: bool,
) -> impl Iterator<Item = usize> {
    let offset = usize::from(!include_current);
    (offset..len + offset).map(move |step| {
        if forward {
            (start + step) % len
        } else {
            (start + len - step % len) % len
        }
    })
}
