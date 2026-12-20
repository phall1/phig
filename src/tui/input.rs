//! Pure terminal-key to semantic-action translation.

use crossterm::event::KeyEvent as CrosstermKey;
use ratcn::runtime::{KeyCode, KeyEvent, Modifiers};

use crate::{
    app::{Action, App, Overlay, View},
    config::KeyBindings,
};

#[cfg(test)]
pub(super) fn resolve_action(
    app: &App,
    bindings: &KeyBindings,
    key: CrosstermKey,
) -> Option<Action> {
    resolve_ratcn_action(app, bindings, key.try_into().ok()?)
}

pub(super) fn resolve_ratcn_action(
    app: &App,
    bindings: &KeyBindings,
    key: KeyEvent,
) -> Option<Action> {
    let default = normalized_action(app, key);
    if matches!(
        app.overlay,
        Overlay::Search { .. } | Overlay::Palette { .. } | Overlay::FilePicker { .. }
    ) {
        // Text-entry overlays are modal: printable text must not be
        // intercepted by a global semantic remap.
        return default;
    }
    if (matches!(app.overlay, Overlay::Help | Overlay::DiffTree(_)) && key.code == KeyCode::Esc)
        || (app.has_errors() && matches!(key.code, KeyCode::Esc | KeyCode::Char('r')))
    {
        // Escape and request recovery are invariant modal controls. A global
        // remap may claim these keys in normal views, but cannot trap a user
        // inside help or a failed request panel.
        return default;
    }
    bindings.resolve_normalized(Some(key), default)
}

/// Readline/fzf-style list steps inside pickers: `Ctrl-n`/`Ctrl-j` down,
/// `Ctrl-p`/`Ctrl-k` up. Plain letters stay query text.
fn picker_step(code: KeyCode, modifiers: Modifiers) -> Option<i32> {
    if !modifiers.ctrl {
        return None;
    }
    match code {
        KeyCode::Char('n' | 'j') => Some(1),
        KeyCode::Char('p' | 'k') => Some(-1),
        _ => None,
    }
}

/// Keys shared by every text-entry overlay: plain characters type,
/// `Backspace` deletes, and `Ctrl-u` clears the query.
fn query_edit(key: KeyEvent) -> Option<Action> {
    let control = key.modifiers.ctrl;
    match key.code {
        KeyCode::Backspace => Some(Action::SearchBackspace),
        KeyCode::Char('u') if control => Some(Action::SearchClear),
        KeyCode::Char(character) if !key.modifiers.ctrl && !key.modifiers.alt => {
            Some(Action::SearchInput(character))
        }
        _ => None,
    }
}

/// A fuzzy picker: list steps move, `Enter` accepts, `Esc` closes, and
/// everything else edits the query.
fn picker_key(key: KeyEvent, step: fn(i32) -> Action, accept: Action) -> Option<Action> {
    if let Some(delta) = picker_step(key.code, key.modifiers) {
        return Some(step(delta));
    }
    match key.code {
        KeyCode::Esc => Some(Action::CancelOverlay),
        KeyCode::Enter => Some(accept),
        KeyCode::Down | KeyCode::Tab => Some(step(1)),
        KeyCode::Up | KeyCode::BackTab => Some(step(-1)),
        _ => query_edit(key),
    }
}

#[cfg(test)]
pub(super) fn key_action(app: &App, key: CrosstermKey) -> Option<Action> {
    normalized_action(app, key.try_into().ok()?)
}

fn normalized_action(app: &App, key: KeyEvent) -> Option<Action> {
    match &app.overlay {
        // Help is a launcher: Esc closes it, and every other key keeps its
        // normal meaning so the sheet leads straight to the action it lists.
        Overlay::Help if key.code == KeyCode::Esc => return Some(Action::CancelOverlay),
        Overlay::Help => {}
        Overlay::Search { .. } => {
            return match key.code {
                KeyCode::Esc => Some(Action::CancelOverlay),
                KeyCode::Enter => Some(Action::AcceptSearch),
                _ => query_edit(key),
            };
        }
        Overlay::Palette { .. } => {
            return picker_key(key, Action::PaletteMove, Action::ExecutePalette);
        }
        Overlay::FilePicker { .. } => {
            return picker_key(key, Action::FilePickerMove, Action::AcceptFilePicker);
        }
        Overlay::None => {}
        Overlay::DiffTree(_) if key.code == KeyCode::Esc => return Some(Action::CancelOverlay),
        Overlay::DiffTree(_) => {}
    }

    if app.has_errors() {
        match key.code {
            KeyCode::Char('r') => return Some(Action::RetryFailed),
            KeyCode::Esc => return Some(Action::DismissErrors),
            _ => {}
        }
    }

    match key.code {
        KeyCode::Down | KeyCode::Char('j') => Some(Action::Move(1)),
        KeyCode::Up | KeyCode::Char('k') => Some(Action::Move(-1)),
        KeyCode::Char('J') => Some(Action::StepCommit(1)),
        KeyCode::Char('K') => Some(Action::StepCommit(-1)),
        KeyCode::PageDown | KeyCode::Char(' ') => Some(Action::Page(1)),
        KeyCode::PageUp => Some(Action::Page(-1)),
        KeyCode::Char('d') if key.modifiers.ctrl => Some(Action::Page(1)),
        KeyCode::Char('l') if key.modifiers.ctrl => Some(Action::Redraw),
        KeyCode::Char('u') if key.modifiers.ctrl => Some(Action::Page(-1)),
        KeyCode::Home | KeyCode::Char('g') => Some(Action::First),
        KeyCode::End | KeyCode::Char('G') => Some(Action::Last),
        KeyCode::Enter => Some(Action::Open),
        KeyCode::Backspace if app.view == View::Tree => Some(Action::Ascend),
        KeyCode::Esc | KeyCode::Backspace => Some(Action::Back),
        KeyCode::Char('q') => Some(Action::Quit),
        KeyCode::Char('m') => Some(Action::ViewLog),
        KeyCode::Char('r') => Some(Action::ViewRefs),
        KeyCode::Char('s') => Some(Action::ViewStatus),
        KeyCode::Char('t') => Some(Action::ViewTree),
        KeyCode::Char('b') => Some(Action::ViewBlame),
        KeyCode::Char('z') => Some(Action::ViewStash),
        KeyCode::Char('v') => Some(Action::Mark),
        KeyCode::Char('c') => Some(Action::StartCompare),
        KeyCode::Char('x') if app.view == View::Compare => Some(Action::SwapCompare),
        KeyCode::Char('M') if app.view == View::Compare => Some(Action::ToggleCompareMode),
        KeyCode::Char('d') if app.view == View::Status => Some(Action::ToggleStatusDiff),
        KeyCode::Char('/') => Some(Action::StartSearch),
        KeyCode::Char(':') => Some(Action::StartPalette),
        KeyCode::Char('f') => Some(Action::StartFilePicker),
        KeyCode::Char('T') => Some(Action::ToggleDiffTree),
        KeyCode::Char('S') => Some(Action::ToggleDiffStyle),
        KeyCode::Char('w') if app.active_diff().is_some() => Some(Action::ToggleDiffContext),
        KeyCode::Left => Some(Action::TreeCollapse),
        KeyCode::Right => Some(Action::TreeExpand),
        KeyCode::Char('-') => Some(Action::TreeCollapseAll),
        KeyCode::Char('=') if key.modifiers.shift => Some(Action::TreeExpandAll),
        KeyCode::Char('+') => Some(Action::TreeExpandAll),
        KeyCode::Char('F') => Some(Action::ToggleDiffFullscreen),
        KeyCode::Char('n') => Some(Action::NextMatch),
        KeyCode::Char('N') => Some(Action::PreviousMatch),
        KeyCode::Tab if dominant_diff(app) => Some(Action::NextFile(1)),
        KeyCode::BackTab if dominant_diff(app) => Some(Action::NextFile(-1)),
        KeyCode::Tab | KeyCode::BackTab => Some(Action::ToggleFocus),
        KeyCode::Char('p') => Some(Action::TogglePreview),
        KeyCode::Char('y') => Some(Action::CopySelection),
        KeyCode::Char('P') if app.view == View::Detail => Some(Action::NextParent),
        KeyCode::Char(']') => Some(Action::NextHunk(1)),
        KeyCode::Char('[') => Some(Action::NextHunk(-1)),
        KeyCode::Char('}') => Some(Action::NextFile(1)),
        KeyCode::Char('{') => Some(Action::NextFile(-1)),
        KeyCode::Char('?') => Some(Action::ToggleHelp),
        _ => None,
    }
}

fn dominant_diff(app: &App) -> bool {
    app.diff_fullscreen || matches!(app.view, View::Detail | View::Compare | View::StatusDiff)
}

/// Handle keys that mutate state outside the regular action return path.
pub fn handle_help_key(app: &mut App, key: &CrosstermKey) -> bool {
    if matches!(app.overlay, Overlay::None) && key.code == crossterm::event::KeyCode::Char('?') {
        app.show_help();
        true
    } else {
        false
    }
}
