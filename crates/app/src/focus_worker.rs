//! Serial background work for Windows focus settings.
//!
//! Changing DND and notification switches can restart the Windows notification
//! service, so doing it on the UI thread freezes the window on every start and
//! stop. One worker owns the Windows objects and applies commands in order.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::{self, JoinHandle};

use pungkas_core::DndMode;

/// Last known state of the focus-session changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FocusStatus {
    pub dnd_failed: bool,
    pub focus_toggle_failed: bool,
    pub apps_failed: bool,
    pub auto_unavailable: bool,
}

impl FocusStatus {
    /// True when the focus banner should report a failed change.
    pub fn any_failed(self) -> bool {
        self.dnd_failed || self.focus_toggle_failed || self.apps_failed || self.auto_unavailable
    }
}

/// Status attached to the command that produced it. The UI ignores an event
/// whose generation is older than the focus state it is currently showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusEvent {
    pub generation: u64,
    pub status: FocusStatus,
}

/// Windows operations owned by the worker thread.
pub trait FocusOperations {
    fn status(&self) -> FocusStatus;

    /// Start a focus session. Caller has already selected the mode.
    fn begin(&mut self) -> FocusStatus;

    /// Restore changes made by the active focus session.
    fn end(&mut self) -> FocusStatus;

    /// Restore any active changes, then rebuild the controller for `mode`.
    fn switch_mode(&mut self, mode: DndMode) -> FocusStatus;

    /// Confirm that automatic DND is still active.
    fn recheck(&mut self) -> FocusStatus;

    /// Restore everything before the application exits.
    fn shutdown(&mut self) -> FocusStatus;
}

/// Sequential state machine; kept separate so ordering is testable without COM.
struct FocusMachine<B> {
    backend: B,
    mode: DndMode,
    active: bool,
}

impl<B: FocusOperations> FocusMachine<B> {
    fn new(backend: B, mode: DndMode) -> Self {
        Self {
            backend,
            mode,
            active: false,
        }
    }

    fn set_focus(&mut self, running: bool, mode: DndMode) -> FocusStatus {
        if mode != self.mode {
            let status = self.backend.switch_mode(mode);
            self.mode = mode;
            self.active = false;
            if !running {
                return status;
            }
        }

        match (running, self.active) {
            (true, false) => {
                self.active = true;
                self.backend.begin()
            }
            (false, true) => {
                self.active = false;
                self.backend.end()
            }
            _ => self.backend.status(),
        }
    }

    fn recheck(&mut self) -> FocusStatus {
        if self.active && self.mode == DndMode::Automatic {
            self.backend.recheck()
        } else {
            self.backend.status()
        }
    }

    fn shutdown(&mut self) {
        self.active = false;
        let _ = self.backend.shutdown();
    }
}

enum Command {
    SetFocus {
        running: bool,
        mode: DndMode,
        generation: u64,
    },
    Recheck {
        generation: u64,
    },
    Shutdown,
}

/// Handle to the focus worker thread.
pub struct FocusWorker {
    tx: Sender<Command>,
    rx: Receiver<FocusEvent>,
    join: Option<JoinHandle<()>>,
}

impl FocusWorker {
    /// Build the Windows objects on the worker thread, then return once the
    /// startup recovery has finished. Later start, stop, mode, and recheck
    /// commands never block the UI.
    pub fn spawn<B, F, W>(initial_mode: DndMode, factory: F, wake: W) -> (Self, FocusStatus)
    where
        B: FocusOperations,
        F: FnOnce() -> (B, FocusStatus) + Send + 'static,
        W: Fn() + Send + 'static,
    {
        let (command_tx, command_rx) = channel();
        let (event_tx, event_rx) = channel();
        let (init_tx, init_rx) = channel();

        let join = thread::Builder::new()
            .name("pungkas-focus".to_owned())
            .spawn(move || {
                // COM and registry objects stay on this one thread for their
                // entire lifetime.
                let (backend, initial) = factory();
                let _ = init_tx.send(initial);
                let mut machine = FocusMachine::new(backend, initial_mode);

                while let Ok(command) = command_rx.recv() {
                    let event = match command {
                        Command::SetFocus {
                            running,
                            mode,
                            generation,
                        } => FocusEvent {
                            generation,
                            status: machine.set_focus(running, mode),
                        },
                        Command::Recheck { generation } => FocusEvent {
                            generation,
                            status: machine.recheck(),
                        },
                        Command::Shutdown => {
                            machine.shutdown();
                            break;
                        }
                    };
                    let _ = event_tx.send(event);
                    wake();
                }
            })
            .expect("spawn focus worker");

        let initial = init_rx.recv().expect("focus worker initialised");
        (
            Self {
                tx: command_tx,
                rx: event_rx,
                join: Some(join),
            },
            initial,
        )
    }

    pub fn set_focus(&self, running: bool, mode: DndMode, generation: u64) {
        let _ = self.tx.send(Command::SetFocus {
            running,
            mode,
            generation,
        });
    }

    pub fn recheck(&self, generation: u64) {
        let _ = self.tx.send(Command::Recheck { generation });
    }

    pub fn poll_event(&self) -> Option<FocusEvent> {
        self.rx.try_recv().ok()
    }

    /// Finish queued work, restore focus changes, and join the thread.
    pub fn shutdown(&mut self) {
        let Some(join) = self.join.take() else {
            return;
        };
        let _ = self.tx.send(Command::Shutdown);
        let _ = join.join();
    }
}

impl Drop for FocusWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::*;

    #[derive(Default)]
    struct RecordingBackend {
        log: Arc<Mutex<Vec<String>>>,
        status: FocusStatus,
        rechecks: usize,
    }

    impl RecordingBackend {
        fn new() -> Self {
            Self::default()
        }

        fn push(&self, entry: &str) {
            self.log.lock().unwrap().push(entry.to_owned());
        }
    }

    impl FocusOperations for RecordingBackend {
        fn status(&self) -> FocusStatus {
            self.status
        }

        fn begin(&mut self) -> FocusStatus {
            self.push("begin");
            self.status
        }

        fn end(&mut self) -> FocusStatus {
            self.push("end");
            self.status
        }

        fn switch_mode(&mut self, mode: DndMode) -> FocusStatus {
            self.push(&format!("switch:{mode:?}"));
            self.status
        }

        fn recheck(&mut self) -> FocusStatus {
            self.rechecks += 1;
            self.push("recheck");
            self.status
        }

        fn shutdown(&mut self) -> FocusStatus {
            self.push("shutdown");
            self.status
        }
    }

    #[test]
    fn start_and_stop_are_applied_in_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            log: log.clone(),
            ..RecordingBackend::new()
        };
        let mut machine = FocusMachine::new(backend, DndMode::Automatic);

        machine.set_focus(true, DndMode::Automatic);
        machine.set_focus(false, DndMode::Automatic);

        assert_eq!(*log.lock().unwrap(), ["begin", "end"]);
    }

    #[test]
    fn changing_mode_while_active_switches_before_beginning_again() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            log: log.clone(),
            ..RecordingBackend::new()
        };
        let mut machine = FocusMachine::new(backend, DndMode::Automatic);

        machine.set_focus(true, DndMode::Automatic);
        machine.set_focus(true, DndMode::Manual);

        assert_eq!(*log.lock().unwrap(), ["begin", "switch:Manual", "begin"]);
    }

    #[test]
    fn recheck_runs_only_for_active_automatic_focus() {
        let backend = RecordingBackend::new();
        let mut machine = FocusMachine::new(backend, DndMode::Automatic);

        machine.recheck();
        machine.set_focus(true, DndMode::Manual);
        machine.recheck();
        machine.set_focus(false, DndMode::Manual);
        machine.set_focus(true, DndMode::Automatic);
        machine.recheck();

        assert_eq!(machine.backend.rechecks, 1);
    }

    #[test]
    fn shutdown_restores_even_when_no_focus_is_active() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            log: log.clone(),
            ..RecordingBackend::new()
        };
        let mut machine = FocusMachine::new(backend, DndMode::Automatic);

        machine.shutdown();

        assert_eq!(*log.lock().unwrap(), ["shutdown"]);
    }

    #[test]
    fn status_reports_any_failure() {
        let ok = FocusStatus::default();
        assert!(!ok.any_failed());
        assert!(FocusStatus {
            dnd_failed: true,
            ..ok
        }
        .any_failed());
        assert!(FocusStatus {
            focus_toggle_failed: true,
            ..ok
        }
        .any_failed());
        assert!(FocusStatus {
            apps_failed: true,
            ..ok
        }
        .any_failed());
        assert!(FocusStatus {
            auto_unavailable: true,
            ..ok
        }
        .any_failed());
    }

    #[test]
    fn worker_emits_each_queued_transition_with_its_generation() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let backend_log = log.clone();
        let (mut worker, initial) = FocusWorker::spawn(
            DndMode::Automatic,
            move || {
                (
                    RecordingBackend {
                        log: backend_log,
                        ..RecordingBackend::new()
                    },
                    FocusStatus::default(),
                )
            },
            || {},
        );
        assert!(!initial.any_failed());

        worker.set_focus(true, DndMode::Automatic, 1);
        worker.set_focus(false, DndMode::Automatic, 2);

        let deadline = Instant::now() + Duration::from_secs(2);
        let mut events: Vec<FocusEvent> = Vec::new();
        while events.len() < 2 && Instant::now() < deadline {
            if let Some(event) = worker.poll_event() {
                events.push(event);
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        worker.shutdown();

        assert_eq!(
            events
                .iter()
                .map(|event| event.generation)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(*log.lock().unwrap(), ["begin", "end", "shutdown"]);
    }
}
