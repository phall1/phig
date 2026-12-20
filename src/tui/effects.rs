//! Bridge between application effects and bounded Git worker queries.

use std::collections::HashMap;

use crate::{
    app::{App, Effect, RequestKind, View},
    runtime::{Coordinator, CoordinatorError, GitQuery, GitResult, RequestKey, Response},
};

use super::TuiError;

mod preview;

#[derive(Default)]
pub(super) struct Pending {
    queries: HashMap<RequestKey, GitQuery>,
    previews: preview::Cache,
}

impl Pending {
    pub(super) fn cached(&self, app: &App, effect: &Effect) -> bool {
        matches!(effect, Effect::LoadPreview { revision, parent_index }
            if self.previews.contains(app, revision, *parent_index))
    }

    pub(super) fn remove(&mut self, key: &RequestKey) {
        self.queries.remove(key);
        if *key == RequestKey::Preview {
            self.previews.cancel();
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.queries.is_empty()
    }

    #[cfg(test)]
    pub(super) fn contains_key(&self, key: &RequestKey) -> bool {
        self.queries.contains_key(key)
    }
}

const REQUEST_KEYS: [RequestKey; 8] = [
    RequestKey::History,
    RequestKey::Preview,
    RequestKey::Refs,
    RequestKey::Status,
    RequestKey::Tree,
    RequestKey::Blame,
    RequestKey::Stashes,
    RequestKey::Compare,
];

/// Invalidate every in-flight request when the view context changes.
/// Returns whether anything was invalidated, so the caller can tell the app
/// which of its outstanding requests will never answer.
pub(super) fn invalidate_for_transition(
    coordinator: &Coordinator,
    pending: &mut Pending,
    previous: View,
    current: View,
) -> bool {
    if view_context(previous) == view_context(current) {
        return false;
    }
    for key in REQUEST_KEYS {
        coordinator.invalidate(key);
        pending.remove(&key);
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewContext {
    History,
    Status,
    Tree,
    Compare,
    Refs,
    Blame,
    Stash,
}

fn view_context(view: View) -> ViewContext {
    match view {
        View::Log | View::Detail => ViewContext::History,
        View::Status | View::StatusDiff => ViewContext::Status,
        View::Tree | View::Blob => ViewContext::Tree,
        View::Compare => ViewContext::Compare,
        View::Refs => ViewContext::Refs,
        View::Blame => ViewContext::Blame,
        View::Stash => ViewContext::Stash,
    }
}

pub(super) fn apply_response(
    app: &mut App,
    coordinator: &Coordinator,
    response: Response,
    pending: &mut Pending,
) -> Result<(), TuiError> {
    if !coordinator.is_current(response.key, response.generation) {
        return Ok(());
    }
    match response.result {
        Ok(GitResult::History(page)) => {
            let effects = app.apply_history(page);
            dispatch_effects(coordinator, app, effects, pending)?;
        }
        Ok(GitResult::CommitDetail(detail)) => {
            pending.previews.complete(&detail);
            app.apply_preview(detail);
        }
        Ok(GitResult::Refs(refs)) => {
            let effects = app.apply_refs(refs);
            dispatch_effects(coordinator, app, effects, pending)?;
        }
        Ok(GitResult::Status(status)) => {
            let effects = app.apply_status(status);
            dispatch_effects(coordinator, app, effects, pending)?;
        }
        Ok(GitResult::Tree(tree)) => app.apply_tree(tree),
        Ok(GitResult::Blob(blob)) => app.apply_blob(blob),
        Ok(GitResult::Blame(blame)) => {
            let effects = app.apply_blame(blame);
            dispatch_effects(coordinator, app, effects, pending)?;
        }
        Ok(GitResult::Stashes(stashes)) => {
            let effects = app.apply_stashes(stashes);
            dispatch_effects(coordinator, app, effects, pending)?;
        }
        Ok(GitResult::Compare(comparison)) => app.apply_comparison(comparison),
        Ok(GitResult::Diff(diff)) => app.apply_working_diff(diff),
        Err(error) => {
            let request = match response.key {
                RequestKey::History => RequestKind::History,
                RequestKey::Preview => {
                    pending.previews.cancel();
                    RequestKind::Preview
                }
                _ => RequestKind::Inspect,
            };
            app.apply_error(request, &error);
        }
    }
    Ok(())
}

pub(super) fn dispatch_effects(
    coordinator: &Coordinator,
    app: &mut App,
    effects: Vec<Effect>,
    pending: &mut Pending,
) -> Result<(), TuiError> {
    for effect in effects {
        if let Effect::LoadPreview {
            revision,
            parent_index,
        } = &effect
            && let Some(detail) = pending.previews.request(app, revision, *parent_index)
        {
            coordinator.invalidate(RequestKey::Preview);
            pending.remove(&RequestKey::Preview);
            app.apply_preview(detail);
            continue;
        }
        let (key, query) = query_for(app, effect);
        submit_or_defer(coordinator, pending, key, query)?;
    }
    Ok(())
}

fn query_for(app: &App, effect: Effect) -> (RequestKey, GitQuery) {
    match effect {
        Effect::LoadHistory { offset, limit } => {
            let query = GitQuery::History {
                repository: app.repository.clone(),
                range: app.history_range(),
                paths: if app.show_mode {
                    Vec::new()
                } else {
                    app.paths.clone()
                },
                offset,
                limit,
            };
            (RequestKey::History, query)
        }
        Effect::LoadPreview {
            revision,
            parent_index,
        } => {
            let query = GitQuery::CommitDetail {
                repository: app.repository.clone(),
                revision,
                parent_index,
                paths: app.preview_paths(),
            };
            (RequestKey::Preview, query)
        }
        Effect::LoadRefs => (
            RequestKey::Refs,
            GitQuery::Refs {
                repository: app.repository.clone(),
            },
        ),
        Effect::LoadStatus => (
            RequestKey::Status,
            GitQuery::Status {
                repository: app.repository.clone(),
                include_ignored: false,
            },
        ),
        Effect::LoadTree { revision, path } => (
            RequestKey::Tree,
            GitQuery::Tree {
                repository: app.repository.clone(),
                revision,
                path,
            },
        ),
        Effect::LoadBlob { id, path } => (
            RequestKey::Tree,
            GitQuery::Blob {
                repository: app.repository.clone(),
                id,
                path,
            },
        ),
        Effect::LoadBlame { revision, path } => (
            RequestKey::Blame,
            GitQuery::Blame {
                repository: app.repository.clone(),
                revision,
                path,
            },
        ),
        Effect::LoadStashes => (
            RequestKey::Stashes,
            GitQuery::Stashes {
                repository: app.repository.clone(),
            },
        ),
        Effect::LoadCompare => (
            RequestKey::Compare,
            GitQuery::Compare {
                repository: app.repository.clone(),
                base: app.inspect.compare_base.clone(),
                head: app.inspect.compare_head.clone(),
                mode: app.inspect.compare_mode,
                paths: app.paths.clone(),
            },
        ),
        Effect::LoadWorkingDiff { path, staged } => (
            RequestKey::Status,
            GitQuery::WorkingDiff {
                repository: app.repository.clone(),
                path,
                staged,
            },
        ),
    }
}

pub(super) fn submit_or_defer(
    coordinator: &Coordinator,
    pending: &mut Pending,
    key: RequestKey,
    query: GitQuery,
) -> Result<(), TuiError> {
    match coordinator.submit(key, query.clone()) {
        Ok(_) => {
            pending.queries.remove(&key);
            Ok(())
        }
        Err(CoordinatorError::Busy) => {
            // Same-key work is coalesced: invalidate the prior accepted
            // generation before retaining only the newest desired query. A
            // response racing queue saturation must not repopulate stale data.
            coordinator.invalidate(key);
            pending.queries.insert(key, query);
            Ok(())
        }
        Err(error @ CoordinatorError::Stopped) => Err(error.into()),
    }
}

pub(super) fn retry_pending(
    coordinator: &Coordinator,
    pending: &mut Pending,
) -> Result<(), TuiError> {
    let queued: Vec<_> = pending
        .queries
        .iter()
        .map(|(key, query)| (*key, query.clone()))
        .collect();
    for (key, query) in queued {
        submit_or_defer(coordinator, pending, key, query)?;
    }
    Ok(())
}
