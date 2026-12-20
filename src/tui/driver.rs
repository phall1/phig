//! Terminal event loop and lifecycle orchestration.

use std::time::{Duration, Instant};

use crossterm::event::{self, Event};
use ratatui::layout::Size;

use crate::{
    app::{Action, App, Effect, Focus, Overlay},
    cli::SelectionKind,
    config::KeyBindings,
    git::GitClient,
    protocol::{SelectionPayload, selection_from_app},
    runtime::{Coordinator, GitResult, RequestKey},
};

#[cfg(unix)]
use super::signals::SignalMonitor;
use super::{
    TuiError,
    effects::{
        Pending, apply_response, dispatch_effects, invalidate_for_transition, retry_pending,
    },
    render::{self, Input, RenderConfig, RenderContext, Renderer},
    session::TerminalSession,
};

#[derive(Debug, Clone, Default)]
pub struct TuiOptions {
    pub no_alt_screen: bool,
    pub mouse: bool,
    pub clipboard_osc52: bool,
    pub bindings: KeyBindings,
    pub render: RenderConfig,
}

pub fn run(app: App, client: GitClient, no_alt_screen: bool) -> Result<(), TuiError> {
    run_configured(
        app,
        client,
        no_alt_screen,
        KeyBindings::default(),
        false,
        false,
    )
}

pub fn run_configured(
    app: App,
    client: GitClient,
    no_alt_screen: bool,
    bindings: KeyBindings,
    mouse: bool,
    clipboard_osc52: bool,
) -> Result<(), TuiError> {
    let render_config = render::legacy_config();
    run_with_options(
        app,
        client,
        TuiOptions {
            no_alt_screen,
            mouse,
            clipboard_osc52,
            bindings,
            render: render_config,
        },
    )
}

pub fn run_with_options(app: App, client: GitClient, options: TuiOptions) -> Result<(), TuiError> {
    let session = TerminalSession::enter_configured(options.no_alt_screen, options.mouse)?;
    run_loop(app, client, None, options, session).map(|_| ())
}

pub fn run_select(
    app: App,
    client: GitClient,
    no_alt_screen: bool,
    bindings: KeyBindings,
    kind: SelectionKind,
    mouse: bool,
    clipboard_osc52: bool,
) -> Result<Option<SelectionPayload>, TuiError> {
    let render_config = render::legacy_config();
    run_select_with_options(
        app,
        client,
        kind,
        TuiOptions {
            no_alt_screen,
            mouse,
            clipboard_osc52,
            bindings,
            render: render_config,
        },
    )
}

pub fn run_select_with_options(
    app: App,
    client: GitClient,
    kind: SelectionKind,
    options: TuiOptions,
) -> Result<Option<SelectionPayload>, TuiError> {
    let session = TerminalSession::enter_controlling_tty(options.no_alt_screen, options.mouse)
        .map_err(|error| {
            if error.to_string().contains("controlling terminal") {
                TuiError::NoControllingTerminal(error.to_string())
            } else {
                TuiError::Terminal(error)
            }
        })?;
    run_loop(app, client, Some(kind), options, session)
}

fn run_loop(
    app: App,
    client: GitClient,
    selection_kind: Option<SelectionKind>,
    options: TuiOptions,
    mut session: TerminalSession,
) -> Result<Option<SelectionPayload>, TuiError> {
    let render_context =
        RenderContext::with_bindings(options.render.clone(), options.bindings.clone());
    let mut state = LoopState {
        app: app.into_terminal(),
        coordinator: Coordinator::new(client, 2, 128),
        options,
        selection_kind,
        pending: Pending::default(),
        selection: None,
        terminating_signal: None,
        render: Renderer::new(render_context),
        size: session.terminal_mut().size()?,
        next_frame: Instant::now(),
        preview: PreviewSchedule::default(),
    };
    #[cfg(unix)]
    let signals = SignalMonitor::new()?;
    state.page_rows();
    state.dispatch(state.app.initial_effects())?;
    while !state.app.should_quit {
        #[cfg(unix)]
        state.drain_signals(&signals, &mut session)?;
        if state.app.should_quit {
            break;
        }
        state.tick(&mut session)?;
    }
    session.restore()?;
    if let Some(signal) = state.terminating_signal {
        Err(TuiError::Terminated(signal))
    } else {
        Ok(state.selection)
    }
}

struct LoopState {
    app: App,
    coordinator: Coordinator,
    options: TuiOptions,
    selection_kind: Option<SelectionKind>,
    pending: Pending,
    selection: Option<SelectionPayload>,
    terminating_signal: Option<i32>,
    render: Renderer,
    size: Size,
    next_frame: Instant,
    preview: PreviewSchedule,
}

const FRAME_INTERVAL: Duration = Duration::from_millis(8);
const BURST_BUDGET: Duration = Duration::from_millis(4);
const PREVIEW_SETTLE: Duration = Duration::from_millis(40);

/// A single step starts Git at the end of the input burst. During sustained
/// movement, wait for the cursor to settle without delaying the list paint.
#[derive(Default)]
pub(super) struct PreviewSchedule {
    last: Option<Instant>,
    queued: Option<(Instant, Effect)>,
}

impl PreviewSchedule {
    pub(super) fn cancel_for_reload(&mut self, effect: &Effect) -> Option<RequestKey> {
        let key = match effect {
            Effect::LoadRefs | Effect::LoadBlame { .. } | Effect::LoadStashes => {
                RequestKey::Preview
            }
            Effect::LoadStatus => RequestKey::Status,
            _ => return None,
        };
        *self = Self::default();
        Some(key)
    }

    pub(super) fn queue(&mut self, effect: Effect, now: Instant) {
        if self.queued.as_ref().is_some_and(|(_, old)| *old == effect) {
            return;
        }
        let repeating = self
            .last
            .is_some_and(|last| now.duration_since(last) < PREVIEW_SETTLE);
        self.last = Some(now);
        let due = if repeating { now + PREVIEW_SETTLE } else { now };
        self.queued = Some((due, effect));
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        self.queued.as_ref().is_some_and(|(due, _)| *due <= now)
    }

    pub(super) fn take(&mut self) -> Option<Effect> {
        self.queued.take().map(|(_, effect)| effect)
    }
}

impl LoopState {
    #[cfg(unix)]
    fn drain_signals(
        &mut self,
        signals: &SignalMonitor,
        session: &mut TerminalSession,
    ) -> Result<(), TuiError> {
        while let Some(signal) = signals.try_recv() {
            self.signal(signal, session)?;
        }
        Ok(())
    }

    fn tick(&mut self, session: &mut TerminalSession) -> Result<(), TuiError> {
        retry_pending(&self.coordinator, &mut self.pending)?;
        if self.preview.due(Instant::now()) {
            self.flush_preview()?;
        }
        self.receive()?;
        if self.app.dirty && Instant::now() >= self.next_frame {
            self.next_frame = Instant::now() + FRAME_INTERVAL;
            session.terminal_mut().draw(|frame| {
                self.size = frame.area().as_size();
                self.render.draw(frame, &self.app);
            })?;
            self.app.dirty = false;
        }
        self.read_events(session)
    }

    fn flush_preview(&mut self) -> Result<(), TuiError> {
        if let Some(effect) = self.preview.take() {
            dispatch_effects(
                &self.coordinator,
                &mut self.app,
                vec![effect],
                &mut self.pending,
            )?;
        }
        Ok(())
    }

    fn dispatch(&mut self, mut effects: Vec<Effect>) -> Result<(), TuiError> {
        let now = Instant::now();
        effects.retain(|effect| {
            if let Some(key) = self.preview.cancel_for_reload(effect) {
                self.coordinator.invalidate(key);
                self.pending.remove(&key);
                return true;
            }
            let key = match effect {
                Effect::LoadPreview { .. } => RequestKey::Preview,
                Effect::LoadWorkingDiff { .. } => RequestKey::Status,
                _ => return true,
            };
            // Reject stale completions immediately, even while the replacement
            // is waiting for the end of a burst.
            self.coordinator.invalidate(key);
            self.pending.remove(&key);
            self.preview.queue(effect.clone(), now);
            if self.pending.cached(&self.app, effect)
                && let Some((due, _)) = &mut self.preview.queued
            {
                *due = now;
            }
            false
        });
        dispatch_effects(&self.coordinator, &mut self.app, effects, &mut self.pending)
    }

    fn page_rows(&mut self) -> usize {
        let size = self.size;
        self.app.diff_split_available =
            render::diff_split_available(&self.app, size.width, size.height);
        self.app
            .set_preview_focus_available(render::preview_focus_available(
                &self.app,
                size.width,
                size.height,
            ));
        render::page_rows(&self.app, size.width, size.height)
    }

    fn receive(&mut self) -> Result<(), TuiError> {
        while let Some(response) = self.coordinator.try_recv() {
            if !self
                .coordinator
                .is_current(response.key, response.generation)
            {
                continue;
            }
            if let Ok(GitResult::History(page)) = &response.result {
                // Applying a page can advance a pending search and synchronously
                // satisfy its preview from cache. Never submit older work after it.
                self.flush_preview()?;
                if page.offset == 0 {
                    self.render.clear_history();
                }
            } else if matches!(
                &response.result,
                Ok(GitResult::Refs(_) | GitResult::Blame(_) | GitResult::Stashes(_))
            ) {
                // Input during a reload can target the old list. The new list
                // chooses its own preview, including when it is empty.
                self.preview = PreviewSchedule::default();
                self.coordinator.invalidate(RequestKey::Preview);
                self.pending.remove(&RequestKey::Preview);
            }
            apply_response(
                &mut self.app,
                &self.coordinator,
                response,
                &mut self.pending,
            )?;
        }
        Ok(())
    }

    fn poll_timeout(&self) -> Duration {
        let active = self.app.history_loading
            || self.app.preview_loading
            || self.app.inspect.loading
            || !self.pending.is_empty();
        let mut timeout = Duration::from_millis(if active { 4 } else { 100 });
        let now = Instant::now();
        if self.app.dirty {
            timeout = timeout.min(self.next_frame.saturating_duration_since(now));
        }
        if let Some((due, _)) = &self.preview.queued {
            timeout = timeout.min(due.saturating_duration_since(now));
        }
        timeout
    }

    fn read_events(&mut self, session: &mut TerminalSession) -> Result<(), TuiError> {
        if !event::poll(self.poll_timeout())? {
            return Ok(());
        }
        // Drain a bounded burst before painting; held keys and pasted input need
        // one current frame, not a chain of expensive intermediate frames.
        let deadline = Instant::now() + BURST_BUDGET;
        for _ in 0..128 {
            self.event(event::read()?, session)?;
            if self.app.should_quit || Instant::now() >= deadline || !event::poll(Duration::ZERO)? {
                break;
            }
        }
        Ok(())
    }

    fn event(&mut self, event: Event, session: &mut TerminalSession) -> Result<(), TuiError> {
        if let Event::Resize(width, height) = event {
            self.size = Size::new(width, height);
            self.page_rows();
            self.app.dirty = true;
            return Ok(());
        }
        match self.render.input(event, &self.app) {
            Some(Input::Action(action)) if !self.select(&action) => self.action(action, session)?,
            Some(Input::Wheel {
                target,
                delta,
                rows,
            }) => {
                self.page_rows();
                let working_diff = self.app.inspect.working_diff_pending.is_some();
                let effects = apply_wheel(&mut self.app, target, delta, rows);
                self.dispatch_selection(effects, working_diff)?;
            }
            Some(Input::Paste(value)) => self.paste(&value)?,
            Some(Input::Interrupt) => {
                #[cfg(unix)]
                {
                    self.terminating_signal = Some(signal_hook::consts::signal::SIGINT);
                }
                self.app.should_quit = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn select(&mut self, action: &Action) -> bool {
        let Some(kind) = self.selection_kind else {
            return false;
        };
        if !matches!(self.app.overlay, Overlay::None) {
            return false;
        }
        if *action == Action::Open
            && let Some(value) = selection_from_app(&self.app, kind)
        {
            self.selection = Some(value);
            self.app.should_quit = true;
            return true;
        }
        if matches!(action, Action::Quit | Action::Back) {
            self.app.should_quit = true;
            return true;
        }
        false
    }

    fn action(&mut self, action: Action, session: &mut TerminalSession) -> Result<(), TuiError> {
        let rows = self.page_rows();
        let previous = self.app.view;
        let working_diff = self.app.inspect.working_diff_pending.is_some();
        let effects = self.app.update(action, rows);
        if self.app.view != previous
            && invalidate_for_transition(
                &self.coordinator,
                &mut self.pending,
                previous,
                self.app.view,
            )
        {
            self.preview = PreviewSchedule::default();
            self.app.abandon_requests(&effects);
            self.dispatch(effects)?;
        } else {
            self.dispatch_selection(effects, working_diff)?;
        }
        if self.app.commits.is_empty() {
            self.render.clear_history();
        }
        if self.app.take_copy_request() {
            self.copy(session)?;
        }
        if self.app.take_redraw_request() {
            session.force_redraw()?;
            self.app.dirty = true;
        }
        Ok(())
    }

    fn dispatch_selection(
        &mut self,
        mut effects: Vec<Effect>,
        working_diff: bool,
    ) -> Result<(), TuiError> {
        if self.app.inspect.working_diff_pending.is_none() {
            // Untracked/ignored status rows produce no replacement request.
            effects.retain(|effect| !matches!(effect, Effect::LoadWorkingDiff { .. }));
            if working_diff {
                self.preview = PreviewSchedule::default();
                self.pending.remove(&RequestKey::Status);
                self.coordinator.invalidate(RequestKey::Status);
            }
        }
        self.dispatch(effects)
    }

    fn copy(&mut self, session: &mut TerminalSession) -> Result<(), TuiError> {
        if !self.options.clipboard_osc52 {
            self.app
                .set_notice("Clipboard copy is disabled by ui.clipboard = \"off\"");
        } else if let Some(value) = self.app.copy_value() {
            session.copy_osc52(&value)?;
            self.app.set_notice("Copied selection with OSC 52");
        } else {
            self.app.set_notice("Nothing stable to copy here");
        }
        Ok(())
    }

    fn paste(&mut self, value: &str) -> Result<(), TuiError> {
        if matches!(
            self.app.overlay,
            Overlay::Search { .. } | Overlay::Palette { .. } | Overlay::FilePicker { .. }
        ) {
            let rows = self.page_rows();
            let working_diff = self.app.inspect.working_diff_pending.is_some();
            let effects = apply_paste(&mut self.app, value, rows);
            self.dispatch_selection(effects, working_diff)?;
        }
        Ok(())
    }

    #[cfg(unix)]
    fn signal(&mut self, signal: i32, session: &mut TerminalSession) -> Result<(), TuiError> {
        use signal_hook::consts::signal::{SIGHUP, SIGINT, SIGTERM, SIGTSTP};
        match signal {
            SIGINT | SIGTERM | SIGHUP => {
                self.terminating_signal = Some(signal);
                self.app.should_quit = true;
            }
            SIGTSTP => {
                session.restore()?;
                signal_hook::low_level::emulate_default_handler(SIGTSTP)?;
                *session = if self.selection_kind.is_some() {
                    TerminalSession::enter_controlling_tty(
                        self.options.no_alt_screen,
                        self.options.mouse,
                    )?
                } else {
                    TerminalSession::enter_configured(
                        self.options.no_alt_screen,
                        self.options.mouse,
                    )?
                };
                self.size = session.terminal_mut().size()?;
                self.page_rows();
                self.app.dirty = true;
            }
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn apply_wheel(app: &mut App, target: Focus, delta: i32, rows: usize) -> Vec<Effect> {
    // Route this move to the pane under the pointer. The next key still
    // belongs to the original keyboard focus.
    let keyboard_focus = std::mem::replace(&mut app.focus, target);
    let effects = app.update(Action::Move(delta), rows);
    app.focus = keyboard_focus;
    effects
}

pub(super) fn apply_paste(app: &mut App, value: &str, page_rows: usize) -> Vec<Effect> {
    value
        .chars()
        .filter(|character| !character.is_control())
        .flat_map(|character| app.update(Action::SearchInput(character), page_rows))
        .collect()
}
