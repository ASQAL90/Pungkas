#[cfg(windows)]
mod windows_app {
    use std::time::Duration;

    use eframe::egui::{self, ViewportBuilder};
    use pungkas_app::session::Session;
    use pungkas_core::{Clock, SystemClock};
    use pungkas_ui::session_view::{self, BreakAction, BreakView, ReviewAction};
    use pungkas_ui::{board_view, Lang};

    #[derive(Default)]
    pub struct PungkasApp {
        session: Session,
        lang: Lang,
    }

    impl eframe::App for PungkasApp {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let now = SystemClock.now_unix_ms();
            let day = local_day(now);
            self.session.poll(now, &day);

            let break_view = self
                .session
                .break_status(now)
                .map(|(remaining_secs, finished)| BreakView {
                    remaining_secs,
                    finished,
                });

            let response =
                board_view::show(ui, &mut self.session.board, &mut self.lang, now, break_view);

            if let Some(index) = response.review_request {
                self.session.open_review(index, &day);
            }

            match response.break_action {
                BreakAction::Skip | BreakAction::Dismiss => self.session.clear_break(),
                BreakAction::Resume => self.session.resume_after_break(now),
                BreakAction::None => {}
            }

            let action = self
                .session
                .review
                .as_ref()
                .map(|dialog| session_view::review_dialog(ui, self.lang, dialog))
                .unwrap_or_default();
            match action {
                ReviewAction::Confirm => self.session.confirm(now),
                ReviewAction::NotYet => self.session.not_yet(),
                ReviewAction::Break(minutes) => self.session.start_break(minutes, now),
                ReviewAction::Later => self.session.dismiss_review(),
                ReviewAction::None => {}
            }

            // Starting a focus timer is a clear signal to stop the break.
            self.session.cancel_break_when_working();

            if self.session.needs_repaint() {
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        }
    }

    /// Local calendar day, used to reset the long-break streak at midnight.
    fn local_day(now_unix_ms: i64) -> String {
        use chrono::{Local, TimeZone};
        Local
            .timestamp_millis_opt(now_unix_ms)
            .single()
            .map(|time| time.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    }

    pub fn run() -> eframe::Result<()> {
        let options = eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title("Pungkas")
                .with_inner_size([420.0, 640.0])
                .with_min_inner_size([360.0, 560.0])
                .with_decorations(false),
            ..Default::default()
        };

        eframe::run_native(
            "Pungkas",
            options,
            Box::new(|_cc| Ok(Box::new(PungkasApp::default()))),
        )
    }
}

#[cfg(windows)]
fn main() -> eframe::Result<()> {
    windows_app::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Pungkas hanya berjalan di Windows.");
}
