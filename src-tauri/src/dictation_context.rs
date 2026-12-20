use crate::storage::AppConfig;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MAX_AGE: Duration = Duration::from_secs(10 * 60);
const MAX_ENTRIES: usize = 5;
const MAX_CHARS: usize = 2000;

type WindowId = (u32, usize);

#[cfg(windows)]
fn foreground_window() -> Option<WindowId> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    let mut pid = 0;
    // SAFETY: The HWND is opaque and the PID output points to a live u32.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || GetWindowThreadProcessId(hwnd, &mut pid) == 0 {
            return None;
        }
        (pid != 0 && pid != std::process::id()).then_some((pid, hwnd as usize))
    }
}

#[cfg(not(windows))]
fn foreground_window() -> Option<WindowId> {
    None
}

fn llm_target(config: &AppConfig) -> [&str; 3] {
    [
        &config.llm_provider,
        &config.llm_model,
        &config.llm_base_url,
    ]
}

#[derive(PartialEq)]
struct Scope {
    window: WindowId,
    target: [String; 3],
    epoch: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Turn(u64);

#[derive(Default)]
pub(crate) struct DictationContext {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    generation: u64,
    scope: Option<Scope>,
    entries: VecDeque<(Instant, String)>,
}

impl DictationContext {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn begin(&self, config: &AppConfig, epoch: &str) -> Option<Turn> {
        self.lock().begin(config, epoch, foreground_window())
    }

    pub(crate) fn reference(&self, turn: &Turn, epoch: &str) -> Vec<String> {
        self.lock().reference(turn, epoch, foreground_window())
    }

    pub(crate) fn remember(&self, turn: &Turn, text: &str, epoch: &str) {
        self.lock().remember(turn, text, epoch, foreground_window());
    }

    pub(crate) fn clear(&self) {
        self.lock().clear();
    }

    pub(crate) fn reset_if_changed(&self, previous: &AppConfig, next: &AppConfig) {
        if previous.llm_context_enabled != next.llm_context_enabled
            || previous.polish_enabled != next.polish_enabled
            || llm_target(previous) != llm_target(next)
        {
            self.clear();
        }
    }
}

impl State {
    fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.scope = None;
        self.entries.clear();
    }

    fn begin(&mut self, config: &AppConfig, epoch: &str, window: Option<WindowId>) -> Option<Turn> {
        let scope = window.map(|window| Scope {
            window,
            target: llm_target(config).map(str::to_owned),
            epoch: epoch.to_owned(),
        });
        if self.scope != scope {
            self.clear();
            self.scope = scope;
        }
        self.scope.as_ref().map(|_| Turn(self.generation))
    }

    fn current(&mut self, turn: &Turn, epoch: &str, window: Option<WindowId>) -> bool {
        // A late callback must not invalidate a newer scope.
        if turn.0 != self.generation {
            return false;
        }
        if !self
            .scope
            .as_ref()
            .is_some_and(|scope| Some(scope.window) == window && scope.epoch == epoch)
        {
            self.clear();
            return false;
        }
        self.entries.retain(|(at, _)| at.elapsed() < MAX_AGE);
        true
    }

    fn reference(&mut self, turn: &Turn, epoch: &str, window: Option<WindowId>) -> Vec<String> {
        if !self.current(turn, epoch, window) {
            return Vec::new();
        }
        self.entries
            .iter()
            .rev()
            .map(|(_, text)| text.clone())
            .collect()
    }

    fn remember(&mut self, turn: &Turn, text: &str, epoch: &str, window: Option<WindowId>) {
        if !self.current(turn, epoch, window) || text.trim().is_empty() {
            return;
        }
        // Keep newest first so the character budget cuts only the oldest retained entry.
        self.entries
            .push_front((Instant::now(), tail(text, MAX_CHARS).to_owned()));
        self.entries.truncate(MAX_ENTRIES);
        let mut remaining = MAX_CHARS;
        self.entries.retain_mut(|(_, value)| {
            if remaining == 0 {
                return false;
            }
            let suffix = tail(value, remaining);
            remaining -= suffix.chars().count();
            if suffix.len() != value.len() {
                *value = suffix.to_owned();
            }
            true
        });
    }
}

fn tail(text: &str, limit: usize) -> &str {
    match text.char_indices().rev().nth(limit) {
        Some((index, ch)) => &text[index + ch.len_utf8()..],
        None => text,
    }
}
