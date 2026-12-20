//! Application state and public state-machine vocabulary.

use crate::domain::{
    Commit, CommitDetail, ComparisonMode, GitPath, HistoryRange, Oid, RefScope, Repository,
};

use super::{PAGE_SIZE, inspect::InspectState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Log,
    Detail,
    Compare,
    Refs,
    Status,
    StatusDiff,
    Tree,
    Blob,
    Blame,
    Stash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Preview,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    None,
    DiffTree(super::DiffTree),
    Help,
    Search {
        draft: String,
        previous_query: String,
        original_selected: usize,
        original_inspect_selected: usize,
        original_scroll: usize,
    },
    Palette {
        draft: String,
        selected: usize,
    },
    FilePicker {
        draft: String,
        selected: usize,
        original_scroll: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Move(i32),
    StepCommit(i32),
    Page(i32),
    First,
    Last,
    Open,
    Back,
    Quit,
    TogglePreview,
    ToggleDiffFullscreen,
    ToggleDiffTree,
    ToggleDiffStyle,
    ToggleDiffContext,
    TreeCollapse,
    TreeExpand,
    TreeCollapseAll,
    TreeExpandAll,
    ToggleFocus,
    StartSearch,
    StartPalette,
    StartFilePicker,
    ToggleHelp,
    SearchInput(char),
    SearchBackspace,
    /// Clear a text overlay's whole query (`Ctrl-u`).
    SearchClear,
    AcceptSearch,
    CancelOverlay,
    PaletteMove(i32),
    ExecutePalette,
    FilePickerMove(i32),
    AcceptFilePicker,
    RetryFailed,
    DismissErrors,
    NextMatch,
    PreviousMatch,
    NextHunk(i32),
    NextFile(i32),
    NextParent,
    ViewLog,
    ViewRefs,
    ViewStatus,
    ViewTree,
    ViewBlame,
    ViewStash,
    Mark,
    StartCompare,
    SwapCompare,
    ToggleCompareMode,
    ToggleStatusDiff,
    Ascend,
    CopySelection,
    Redraw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    LoadHistory {
        offset: usize,
        limit: usize,
    },
    LoadPreview {
        revision: String,
        parent_index: usize,
    },
    LoadRefs,
    LoadStatus,
    LoadTree {
        revision: String,
        path: Option<GitPath>,
    },
    LoadBlob {
        id: Oid,
        path: Option<GitPath>,
    },
    LoadBlame {
        revision: String,
        path: GitPath,
    },
    LoadStashes,
    LoadCompare,
    LoadWorkingDiff {
        path: GitPath,
        staged: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestKind {
    History,
    Preview,
    Inspect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestFailure {
    pub operation: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    pub name: &'static str,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionTarget {
    Commit,
    Ref,
    File,
    Hunk,
    Line,
    Compare,
}

impl SelectionTarget {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Commit => "COMMIT",
            Self::Ref => "REF",
            Self::File => "FILE",
            Self::Hunk => "HUNK",
            Self::Line => "LINE",
            Self::Compare => "COMPARE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionContract {
    pub target: SelectionTarget,
    pub accept_key: String,
    pub cancel_keys: String,
}

impl SelectionContract {
    pub fn new(target: SelectionTarget, accept_key: String, cancel_keys: String) -> Self {
        Self {
            target,
            accept_key,
            cancel_keys,
        }
    }

    #[cfg(test)]
    pub fn default_keys(target: SelectionTarget) -> Self {
        Self::new(target, "Enter".into(), "Esc/q".into())
    }
}

#[derive(Debug)]
pub struct App {
    pub repository: Repository,
    pub revision: String,
    /// Whether `revision` was named by the user rather than defaulted.
    pub revision_explicit: bool,
    /// Extra ref families the log walks alongside `revision`.
    pub ref_scope: RefScope,
    pub revision_label: Option<String>,
    pub paths: Vec<GitPath>,
    pub show_mode: bool,
    pub view: View,
    pub focus: Focus,
    pub overlay: Overlay,
    pub commits: Vec<Commit>,
    pub selected: usize,
    pub selected_oid: Option<Oid>,
    pub preview: Option<CommitDetail>,
    pub history_loading: bool,
    pub preview_loading: bool,
    pub has_more: bool,
    pub history_page_size: usize,
    pub show_preview: bool,
    /// Whether the active terminal layout currently exposes the preview pane.
    /// The TUI adapter supplies this semantic fact; the app never owns geometry.
    pub preview_focus_available: bool,
    pub diff_scroll: usize,
    /// Patch rows on screen during the last update, so scrolling stops when
    /// the final page is full. Zero means unknown and disables the clamp.
    pub diff_viewport: usize,
    /// Expand the active patch without changing its semantic view or selection.
    pub diff_fullscreen: bool,
    pub diff_split: bool,
    pub diff_split_available: bool,
    /// Hide unchanged context without altering the Git patch or source anchor.
    pub diff_changes_only: bool,
    pub(super) fullscreen_previous_focus: Focus,
    pub(super) search_previous_changes_only: bool,
    pub(super) file_picker_cache: Option<super::files::FilePickerCache>,
    pub(super) preview_index: Option<super::patch::PatchIndex>,
    pub(super) terminal_owned: bool,
    pub(super) working_index: Option<super::patch::PatchIndex>,
    pub(super) comparison_index: Option<super::patch::PatchIndex>,
    pub(super) blob_text: Option<super::inspect::BlobText>,
    /// Revision the detail view shows; it need not be the log selection
    /// (a stash, a blame line, or `phig show REV`).
    pub(super) detail_target: Option<String>,
    pub parent_index: usize,
    pub search_query: String,
    /// Direction of a search waiting for another history page (`true` is forward).
    pub search_pending: Option<bool>,
    /// The last search step found nothing in the active surface.
    pub search_miss: bool,
    pub history_error: Option<RequestFailure>,
    pub preview_error: Option<RequestFailure>,
    pub inspect_error: Option<RequestFailure>,
    pub inspect: InspectState,
    pub view_stack: Vec<View>,
    pub marked_oid: Option<Oid>,
    pub selection_contract: Option<SelectionContract>,
    pub should_quit: bool,
    pub notice: Option<String>,
    pub copy_requested: bool,
    pub redraw_requested: bool,
    pub dirty: bool,
}

impl App {
    pub fn new(
        repository: Repository,
        revision: String,
        paths: Vec<GitPath>,
        start_in_detail: bool,
    ) -> Self {
        Self {
            repository,
            revision,
            revision_explicit: true,
            ref_scope: RefScope::default(),
            revision_label: None,
            paths,
            show_mode: start_in_detail,
            view: if start_in_detail {
                View::Detail
            } else {
                View::Log
            },
            focus: Focus::List,
            overlay: Overlay::None,
            commits: Vec::new(),
            selected: 0,
            selected_oid: None,
            preview: None,
            history_loading: true,
            preview_loading: start_in_detail,
            has_more: true,
            history_page_size: PAGE_SIZE,
            show_preview: true,
            preview_focus_available: true,
            diff_scroll: 0,
            diff_viewport: 0,
            diff_fullscreen: false,
            diff_split: false,
            diff_split_available: false,
            diff_changes_only: false,
            fullscreen_previous_focus: Focus::List,
            search_previous_changes_only: false,
            file_picker_cache: None,
            preview_index: None,
            terminal_owned: false,
            working_index: None,
            comparison_index: None,
            blob_text: None,
            detail_target: None,
            parent_index: 0,
            search_query: String::new(),
            search_pending: None,
            search_miss: false,
            history_error: None,
            preview_error: None,
            inspect_error: None,
            inspect: InspectState::new(),
            view_stack: Vec::new(),
            marked_oid: None,
            selection_contract: None,
            should_quit: false,
            notice: None,
            copy_requested: false,
            redraw_requested: false,
            dirty: true,
        }
    }

    pub fn set_history_page_size(&mut self, size: usize) {
        self.history_page_size = size.clamp(1, 4096);
    }

    pub fn set_start_view(
        &mut self,
        view: View,
        compare_base: Option<String>,
        compare_head: String,
        compare_mode: ComparisonMode,
    ) {
        self.view = view;
        self.show_mode = view == View::Detail;
        if self.show_mode {
            self.detail_target = Some(self.revision.clone());
        }
        self.inspect.compare_base = compare_base.unwrap_or_else(|| "main".into());
        self.inspect.compare_head = compare_head;
        self.inspect.compare_mode = compare_mode;
        self.inspect.loading = !matches!(view, View::Log | View::Detail);
        self.history_loading = matches!(view, View::Log | View::Detail);
    }

    pub fn initial_effects(&self) -> Vec<Effect> {
        match self.view {
            View::Log => vec![Effect::LoadHistory {
                offset: 0,
                limit: self.history_page_size,
            }],
            View::Detail => vec![
                Effect::LoadHistory {
                    offset: 0,
                    limit: self.history_page_size,
                },
                Effect::LoadPreview {
                    revision: self.revision.clone(),
                    parent_index: 0,
                },
            ],
            View::Compare => vec![Effect::LoadCompare],
            View::Refs => vec![Effect::LoadRefs],
            View::Status => vec![Effect::LoadStatus],
            View::StatusDiff => Vec::new(),
            View::Tree => vec![Effect::LoadTree {
                revision: self.revision.clone(),
                path: self.inspect.tree_path.clone(),
            }],
            View::Blame => self
                .inspect
                .blame_path
                .clone()
                .or_else(|| self.paths.first().cloned())
                .map(|path| Effect::LoadBlame {
                    revision: self.revision.clone(),
                    path,
                })
                .into_iter()
                .collect(),
            View::Stash => vec![Effect::LoadStashes],
            View::Blob => Vec::new(),
        }
    }

    /// What the history walk covers. The endpoint is carried only when the user
    /// named it or when no ref scope defines the walk on its own.
    pub fn history_range(&self) -> HistoryRange {
        HistoryRange {
            revision: (self.revision_explicit || self.ref_scope.is_empty())
                .then(|| self.revision.clone()),
            scope: self.ref_scope,
        }
    }

    /// Narrow the log back to one endpoint, dropping any ref scope.
    pub fn focus_revision(&mut self, revision: String, label: Option<String>) {
        self.revision = revision;
        self.revision_label = label;
        self.revision_explicit = true;
        self.ref_scope = RefScope::default();
    }

    pub fn selected_commit(&self) -> Option<&Commit> {
        self.commits.get(self.selected)
    }

    pub(crate) fn browsing_history(&self) -> bool {
        self.view == View::Log
            || (self.view == View::Detail && self.view_stack.last() == Some(&View::Log))
    }

    pub fn preview_paths(&self) -> Vec<GitPath> {
        if self.view == View::Blame
            || (self.view == View::Detail && self.view_stack.last() == Some(&View::Blame))
        {
            self.inspect.blame_path.clone().into_iter().collect()
        } else {
            self.paths.clone()
        }
    }
}
