//! Session-local LRU for small, immutable log previews.

use std::{collections::VecDeque, path::PathBuf};

use crate::{
    app::App,
    domain::{CommitDetail, GitPath, ObjectFormat, Oid, Signature},
};

const ENTRIES: usize = 16;
const ENTRY_BYTES: usize = 128 * 1024;

#[derive(Default)]
pub(super) struct Cache {
    requested: Option<Key>,
    entries: VecDeque<(Key, CommitDetail)>,
}

#[derive(PartialEq, Eq)]
struct Key {
    root: PathBuf,
    git_dir: PathBuf,
    id: Oid,
    parent: usize,
    paths: Vec<GitPath>,
    detail_budget: usize,
}

impl Key {
    fn new(app: &App, revision: &str, parent: usize) -> Option<Self> {
        if !app.browsing_history() {
            return None;
        }
        let repo = &app.repository;
        let id = Oid::parse_with_format(revision, repo.object_format).ok()?;
        if id.algorithm == ObjectFormat::Unknown || id.hex != revision {
            return None;
        }
        let bytes = size_of::<Self>()
            + id.hex.len()
            + repo.root.as_os_str().len()
            + repo.git_dir.as_os_str().len()
            + size_of_val(app.paths.as_slice());
        let remaining = ENTRY_BYTES.checked_sub(bytes)?;
        let detail_budget =
            remaining.checked_sub(app.paths.iter().map(path_bytes).sum::<usize>())?;
        Some(Self {
            root: repo.root.clone(),
            git_dir: repo.git_dir.clone(),
            id,
            parent,
            paths: app.paths.clone(),
            detail_budget,
        })
    }
}

impl Cache {
    pub(super) fn contains(&self, app: &App, revision: &str, parent: usize) -> bool {
        Key::new(app, revision, parent)
            .is_some_and(|key| self.entries.iter().any(|(cached, _)| *cached == key))
    }

    pub(super) fn cancel(&mut self) {
        self.requested = None;
    }

    // Keep the dispatch-time key through queue retries. Only current-generation
    // responses reach complete(), and a newer preview always replaces this key.
    pub(super) fn request(
        &mut self,
        app: &App,
        revision: &str,
        parent: usize,
    ) -> Option<CommitDetail> {
        self.requested = Key::new(app, revision, parent);
        let key = self.requested.as_ref()?;
        let index = self.entries.iter().position(|(cached, _)| cached == key)?;
        let entry = self.entries.remove(index)?;
        let detail = entry.1.clone();
        self.entries.push_front(entry);
        self.cancel();
        Some(detail)
    }

    pub(super) fn complete(&mut self, detail: &CommitDetail) {
        let Some(key) = self.requested.take() else {
            return;
        };
        if key.id != detail.commit.id || detail.diff.truncated || !fits(detail, key.detail_budget) {
            return;
        }
        if self.entries.len() == ENTRIES {
            self.entries.pop_back();
        }
        self.entries.push_front((key, detail.clone()));
    }
}

fn path_bytes(path: &GitPath) -> usize {
    path.bytes_base64().len() + path.display.len()
}

fn signature_bytes(signature: &Signature) -> usize {
    signature.name.len() + signature.email.len() + signature.timezone.len()
}

// Charge the cloned vectors and their nested payloads. Reject large patches
// before walking their lines or allocating a second copy.
fn fits(detail: &CommitDetail, budget: usize) -> bool {
    let commit = &detail.commit;
    let diff = &detail.diff;
    let mut bytes = size_of::<CommitDetail>()
        + commit.id.hex.len()
        + commit.subject.len()
        + commit.body.len()
        + signature_bytes(&commit.author)
        + signature_bytes(&commit.committer)
        + detail.selected_parent.as_ref().map_or(0, |id| id.hex.len())
        + size_of_val(commit.parents.as_slice())
        + size_of_val(commit.decorations.as_slice())
        + size_of_val(diff.lines.as_slice())
        + size_of_val(diff.files.as_slice());
    if bytes > budget {
        return false;
    }
    bytes += commit.parents.iter().map(|id| id.hex.len()).sum::<usize>();
    bytes += commit.decorations.iter().map(String::len).sum::<usize>();
    bytes += diff.lines.iter().map(|line| line.text.len()).sum::<usize>();
    for file in &diff.files {
        bytes += size_of_val(file.hunks.as_slice())
            + file.old_path.as_ref().map_or(0, path_bytes)
            + file.new_path.as_ref().map_or(0, path_bytes);
    }
    bytes <= budget
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Action, Effect, View},
        domain::{Commit, Repository},
        git::{GitClient, GitError},
        runtime::{Coordinator, GitResult, RequestKey, Response},
        tui::effects::{Pending, apply_response, dispatch_effects, query_for},
    };

    fn fixture() -> (App, CommitDetail) {
        let repo = Repository {
            root: "/missing/repo".into(),
            git_dir: "/missing/repo/.git".into(),
            worktree: None,
            object_format: ObjectFormat::Sha1,
            bare: true,
            git_version: String::new(),
            head: None,
            branch: None,
        };
        let signature = Signature {
            name: "Test".into(),
            email: String::new(),
            timestamp: 0,
            timezone: "Z".into(),
        };
        let commit = Commit {
            id: "a".repeat(40).parse().unwrap(),
            author: signature.clone(),
            committer: signature,
            parents: vec![],
            subject: "Preview".into(),
            body: String::new(),
            decorations: vec![],
        };
        let mut app = App::new(repo, "HEAD".into(), vec![], false);
        app.commits.push(commit.clone());
        let detail = CommitDetail {
            commit,
            selected_parent: None,
            diff: crate::app::patch::fixture(),
        };
        (app, detail)
    }

    #[test]
    fn history_detail_hit_supersedes_queued_and_in_flight_previews() {
        let (mut app, detail) = fixture();
        let mut pending = Pending::default();
        let coordinator = Coordinator::new(GitClient::default(), 1, 8);
        let effect = Effect::LoadPreview {
            revision: detail.commit.id.to_string(),
            parent_index: 0,
        };
        let key = RequestKey::Preview;
        dispatch_effects(&coordinator, &mut app, vec![effect], &mut pending).unwrap();
        let response = Response {
            key,
            generation: 1,
            result: Ok(GitResult::CommitDetail(detail.clone())),
        };
        apply_response(&mut app, &coordinator, response, &mut pending).unwrap();
        app.update(Action::Open, 10);
        assert_eq!(app.view, View::Detail);
        let mut next = detail.commit.clone();
        next.id.hex = "b".repeat(40);
        app.commits.push(next);
        let forward = app.update(Action::StepCommit(1), 10);
        assert_eq!(app.selected, 1);
        let (_, query) = query_for(&app, forward[0].clone());
        let generation = coordinator.submit(key, query.clone()).unwrap();
        pending.queries.insert(key, query);
        let back = app.update(Action::StepCommit(-1), 10);
        assert_eq!(app.selected, 0);
        dispatch_effects(&coordinator, &mut app, back, &mut pending).unwrap();
        assert!(!coordinator.is_current(key, generation));
        assert!(pending.is_empty());
        assert!(!app.preview_loading);
        let stale = Response {
            key,
            generation,
            result: Err(GitError::Timeout("stale preview")),
        };
        apply_response(&mut app, &coordinator, stale, &mut pending).unwrap();
        assert!(app.preview_error.is_none());
        assert_eq!(app.preview, Some(detail));
    }

    #[test]
    fn key_captures_original_repo_paths_parent_and_full_oid() {
        let (mut app, detail) = fixture();
        let id = &detail.commit.id.hex;
        let mut cache = Cache::default();
        assert!(cache.request(&app, id, 0).is_none());
        app.paths.push(GitPath::new([0xff]));
        cache.complete(&detail);
        assert!(cache.request(&app, id, 0).is_none());
        app.paths.clear();
        assert!(cache.request(&app, id, 1).is_none());
        assert!(cache.request(&app, &"b".repeat(40), 0).is_none());
        assert!(cache.request(&app, id, 0).is_some());
        app.repository.git_dir = "another".into();
        assert!(cache.request(&app, id, 0).is_none());
        assert!(Key::new(&app, "HEAD", 0).is_none());
        assert!(Key::new(&app, &id[..12], 0).is_none());
        app.view = View::StatusDiff;
        assert!(Key::new(&app, id, 0).is_none());
        app.view = View::Detail;
        app.view_stack.push(View::Blame);
        assert!(Key::new(&app, id, 0).is_none());
    }

    #[test]
    fn key_and_patch_share_one_entry_budget() {
        let (mut app, mut detail) = fixture();
        let id = &detail.commit.id.hex;
        app.paths.push(GitPath::new(vec![b'p'; ENTRY_BYTES]));
        assert!(Key::new(&app, id, 0).is_none());
        app.paths[0] = GitPath::new(vec![b'p'; ENTRY_BYTES / 4]);
        detail.diff.lines[0].text = "x".repeat(ENTRY_BYTES / 2);
        assert!(fits(&detail, ENTRY_BYTES));
        let mut cache = Cache::default();
        cache.request(&app, id, 0);
        cache.complete(&detail);
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn skips_large_and_truncated_previews_and_evicts_least_recent() {
        let (app, mut detail) = fixture();
        let mut cache = Cache::default();
        let id = detail.commit.id.to_string();
        cache.request(&app, &id, 0);
        detail.diff.truncated = true;
        cache.complete(&detail);
        detail.diff.truncated = false;
        assert!(cache.request(&app, &id, 0).is_none());
        detail.commit.body = "x".repeat(ENTRY_BYTES);
        cache.complete(&detail);
        assert!(cache.entries.is_empty());
        detail.commit.body.clear();
        for i in 0..ENTRIES {
            detail.commit.id.hex = format!("{i:040x}");
            cache.request(&app, &detail.commit.id.hex, 0);
            cache.complete(&detail);
        }
        assert!(cache.request(&app, &"0".repeat(40), 0).is_some());
        detail.commit.id.hex = id.clone();
        cache.request(&app, &id, 0);
        cache.complete(&detail);
        assert_eq!(cache.entries.len(), ENTRIES);
        assert!(cache.request(&app, &format!("{:040x}", 1), 0).is_none());
    }
}
