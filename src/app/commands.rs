//! Canonical semantic command catalog shared by config, palette, and input adapters.

use super::{Action, App, PaletteCommand, View};

/// A semantic command's stable configuration name and human-facing palette label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDescriptor {
    pub semantic_name: Option<&'static str>,
    pub palette_label: &'static str,
    pub action: Action,
}

macro_rules! command {
    ($semantic:literal, $label:literal, $action:expr) => {
        CommandDescriptor {
            semantic_name: Some($semantic),
            palette_label: $label,
            action: $action,
        }
    };
    ($label:literal, $action:expr) => {
        CommandDescriptor {
            semantic_name: None,
            palette_label: $label,
            action: $action,
        }
    };
}

/// The single catalog for configurable action names and palette presentation.
pub const COMMANDS: &[CommandDescriptor] = &[
    command!("move-down", "Move down", Action::Move(1)),
    command!("move-up", "Move up", Action::Move(-1)),
    command!("page-down", "Page down", Action::Page(1)),
    command!("page-up", "Page up", Action::Page(-1)),
    command!("first", "First item", Action::First),
    command!("last", "Last item", Action::Last),
    command!("open", "Inspect commit", Action::Open),
    command!("back", "Back", Action::Back),
    command!("quit", "Quit", Action::Quit),
    command!("toggle-preview", "Toggle preview", Action::TogglePreview),
    command!(
        "toggle-diff-fullscreen",
        "Toggle full-screen diff",
        Action::ToggleDiffFullscreen
    ),
    command!("toggle-focus", "Toggle focus", Action::ToggleFocus),
    command!(
        "toggle-diff-tree",
        "Browse changed-file tree",
        Action::ToggleDiffTree
    ),
    command!(
        "toggle-diff-style",
        "Toggle split/unified diff",
        Action::ToggleDiffStyle
    ),
    command!(
        "toggle-diff-context",
        "Toggle changes-only diff",
        Action::ToggleDiffContext
    ),
    command!(
        "diff-tree-collapse",
        "Collapse changed directory",
        Action::TreeCollapse
    ),
    command!(
        "diff-tree-expand",
        "Expand changed directory",
        Action::TreeExpand
    ),
    command!(
        "diff-tree-collapse-all",
        "Collapse all changed directories",
        Action::TreeCollapseAll
    ),
    command!(
        "diff-tree-expand-all",
        "Expand all changed directories",
        Action::TreeExpandAll
    ),
    command!("search", "Search", Action::StartSearch),
    command!("palette", "Open command palette", Action::StartPalette),
    command!(
        "file-picker",
        "Open changed-file picker",
        Action::StartFilePicker
    ),
    command!("help", "Show help", Action::ToggleHelp),
    command!("next-match", "Next search match", Action::NextMatch),
    command!(
        "previous-match",
        "Previous search match",
        Action::PreviousMatch
    ),
    command!("next-hunk", "Next hunk", Action::NextHunk(1)),
    command!("previous-hunk", "Previous hunk", Action::NextHunk(-1)),
    command!("next-file", "Next changed file", Action::NextFile(1)),
    command!(
        "previous-file",
        "Previous changed file",
        Action::NextFile(-1)
    ),
    command!("next-parent", "Next merge parent", Action::NextParent),
    command!(
        "next-commit",
        "Next commit in history",
        Action::StepCommit(1)
    ),
    command!(
        "previous-commit",
        "Previous commit in history",
        Action::StepCommit(-1)
    ),
    command!("view-log", "View history", Action::ViewLog),
    command!("view-refs", "View refs", Action::ViewRefs),
    command!("view-status", "View status", Action::ViewStatus),
    command!("view-tree", "View tree", Action::ViewTree),
    command!("view-blame", "View blame", Action::ViewBlame),
    command!("view-stash", "View stashes", Action::ViewStash),
    command!("mark", "Mark comparison endpoint", Action::Mark),
    command!("compare", "Compare revisions", Action::StartCompare),
    command!("swap-compare", "Swap comparison sides", Action::SwapCompare),
    command!(
        "toggle-compare-mode",
        "Toggle merge-base comparison",
        Action::ToggleCompareMode
    ),
    command!(
        "toggle-status-diff",
        "Toggle staged/unstaged diff",
        Action::ToggleStatusDiff
    ),
    command!("ascend", "Ascend tree", Action::Ascend),
    command!("copy-selection", "Copy selection", Action::CopySelection),
    command!("redraw", "Redraw terminal", Action::Redraw),
    command!("Retry failed request", Action::RetryFailed),
    command!("Dismiss errors", Action::DismissErrors),
];

impl Action {
    pub fn semantic_name(&self) -> &'static str {
        COMMANDS
            .iter()
            .find_map(|command| {
                (command.action == *self)
                    .then_some(command.semantic_name)
                    .flatten()
            })
            .unwrap_or("internal")
    }

    pub fn from_semantic_name(value: &str) -> Option<Self> {
        COMMANDS.iter().find_map(|command| {
            (command.semantic_name == Some(value)).then(|| command.action.clone())
        })
    }
}

/// Commands everyone already knows by key. With no query the palette lists
/// what people come to discover first and these last.
fn is_basic(action: &Action) -> bool {
    matches!(
        action,
        Action::Move(_)
            | Action::Page(_)
            | Action::First
            | Action::Last
            | Action::Back
            | Action::Quit
            | Action::Redraw
            | Action::TreeCollapse
            | Action::TreeExpand
            | Action::TreeCollapseAll
            | Action::TreeExpandAll
    )
}

pub fn palette_commands(query: &str) -> Vec<PaletteCommand> {
    let mut ranked = crate::fuzzy::ranked(COMMANDS, query, |command| command.palette_label);
    if query.trim().is_empty() {
        ranked.sort_by_key(|command| is_basic(&command.action));
    }
    ranked
        .into_iter()
        .map(|command| PaletteCommand {
            name: command.palette_label,
            action: command.action.clone(),
        })
        .collect()
}

impl App {
    /// Suggestions change with the view; a typed query always searches the
    /// full catalog in its normal relevance order.
    pub(crate) fn commands_for_palette(&self, query: &str) -> Vec<PaletteCommand> {
        let mut commands = palette_commands(query);
        if !query.trim().is_empty() {
            return commands;
        }
        let suggested: &[Action] = match self.view {
            View::Log => &[
                Action::Open,
                Action::StartSearch,
                Action::StartCompare,
                Action::ViewRefs,
                Action::ViewStatus,
            ],
            View::Detail | View::Compare | View::StatusDiff => &[
                Action::StartFilePicker,
                Action::ToggleDiffTree,
                Action::NextHunk(1),
                Action::ToggleDiffFullscreen,
                Action::ToggleDiffStyle,
                Action::ToggleDiffContext,
            ],
            View::Refs if self.inspect.compare_picker => {
                &[Action::Open, Action::StartSearch, Action::Back]
            }
            View::Refs => &[Action::ViewLog, Action::StartCompare, Action::StartSearch],
            View::Status => &[
                Action::ToggleStatusDiff,
                Action::ViewTree,
                Action::StartSearch,
            ],
            View::Tree | View::Blob => &[Action::ViewBlame, Action::StartSearch, Action::ViewLog],
            View::Blame | View::Stash => {
                &[Action::StartSearch, Action::CopySelection, Action::ViewLog]
            }
        };
        commands.sort_by_key(|command| {
            suggested
                .iter()
                .position(|action| *action == command.action)
                .unwrap_or(usize::MAX)
        });
        if self.view == View::Refs
            && self.inspect.compare_picker
            && let Some(command) = commands
                .iter_mut()
                .find(|command| command.action == Action::Open)
        {
            command.name = "Compare with selected ref";
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Action, COMMANDS, is_basic, palette_commands};

    #[test]
    fn semantic_catalog_has_unique_round_tripping_names() {
        let configurable = COMMANDS
            .iter()
            .filter_map(|command| command.semantic_name.map(|name| (name, &command.action)))
            .collect::<Vec<_>>();
        let names = configurable
            .iter()
            .map(|(name, _)| *name)
            .collect::<HashSet<_>>();
        assert_eq!(names.len(), configurable.len());
        for (name, action) in configurable {
            assert_eq!(action.semantic_name(), name);
            assert_eq!(Action::from_semantic_name(name).as_ref(), Some(action));
        }
    }

    #[test]
    fn palette_is_derived_from_the_same_catalog() {
        assert_eq!(palette_commands("").len(), COMMANDS.len());
        let browse = palette_commands("");
        assert!(!is_basic(&browse[0].action));
        assert!(is_basic(&browse.last().unwrap().action));
        assert_eq!(palette_commands("retry")[0].action, Action::RetryFailed);
    }
}
