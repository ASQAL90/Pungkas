/// Interface language. Indonesian is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Id,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::Id => Self::En,
            Self::En => Self::Id,
        }
    }

    /// Label for the toggle button: show the language you can switch to.
    pub fn button_label(self) -> &'static str {
        match self {
            Self::Id => "EN",
            Self::En => "ID",
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Self::Id => &ID,
            Self::En => &EN,
        }
    }
}

pub struct Strings {
    pub app_name: &'static str,
    pub language: &'static str,
    pub task: &'static str,
    pub timer: &'static str,
    pub priority: &'static str,
    pub status: &'static str,
    pub categories: [&'static str; 4],
    pub category_details: [&'static str; 4],
    pub minutes: &'static str,
    pub start: &'static str,
    pub pause: &'static str,
    pub up: &'static str,
    pub down: &'static str,
    pub done: &'static str,
    pub finished: &'static str,
    pub empty_board: &'static str,
    pub history: &'static str,
    pub help: &'static str,
    pub philosophy: &'static str,
    pub credits: &'static str,
    pub back: &'static str,
    pub close: &'static str,
    pub undo: &'static str,
    pub task_completed: &'static str,
    pub timer_up: &'static str,
    /// Contains one `{}` for the task title.
    pub finish_question: &'static str,
    pub untitled_task: &'static str,
    pub yes_finished: &'static str,
    pub confirm_again: &'static str,
    pub confirm_hint: &'static str,
    pub not_yet: &'static str,
    pub later: &'static str,
    pub short_break_body: &'static str,
    pub long_break_body: &'static str,
    pub start_break: &'static str,
    pub skip_break: &'static str,
    pub break_label: &'static str,
    pub break_done: &'static str,
    pub resume_task: &'static str,
    pub dnd_reminder: &'static str,
    pub open_settings: &'static str,
    pub dnd_shortcut_hint: &'static str,
    pub switch_title: &'static str,
    /// Contains two `{}` placeholders: the running task, then the new task.
    pub switch_body: &'static str,
    pub switch_confirm: &'static str,
    pub switch_cancel: &'static str,
    pub history_empty: &'static str,
    pub help_lines: &'static [&'static str],
    pub philosophy_rows: &'static [(&'static str, &'static str)],
    pub credit_lines: &'static [&'static str],
}

pub static ID: Strings = Strings {
    app_name: "Pungkas",
    language: "Ganti bahasa",
    task: "Tugas",
    timer: "Timer",
    priority: "Prio",
    status: "Status",
    categories: [
        "Lakukan sekarang",
        "Jadwalkan",
        "Delegasikan",
        "Hapus / tunda",
    ],
    category_details: [
        "Penting + Mendesak",
        "Penting + Tidak mendesak",
        "Tidak penting + Mendesak",
        "Tidak penting + Tidak mendesak",
    ],
    minutes: "mnt",
    start: "Mulai",
    pause: "Jeda",
    up: "Naikkan prioritas",
    down: "Turunkan prioritas",
    done: "Selesai",
    finished: "Selesai",
    empty_board: "Belum ada tugas. Tambah satu.",
    history: "Riwayat",
    help: "Bantuan",
    philosophy: "Filosofi",
    credits: "Kredit",
    back: "Kembali",
    close: "Tutup",
    undo: "Batalkan",
    task_completed: "Tugas selesai.",
    timer_up: "Timer habis",
    finish_question: "Tugas \"{}\" sudah selesai?",
    untitled_task: "(tanpa judul)",
    yes_finished: "Sudah selesai",
    confirm_again: "Tekan lagi untuk konfirmasi",
    confirm_hint: "Tugas belum dihapus. Tekan sekali lagi untuk mengakhiri.",
    not_yet: "Belum selesai",
    later: "Nanti",
    short_break_body: "Istirahat 10 menit. Kumpulkan niat, lalu lanjut lagi.",
    long_break_body: "Timer habis dua kali untuk tugas ini. Istirahat lebih panjang dulu.",
    start_break: "Mulai istirahat",
    skip_break: "Lewati",
    break_label: "Istirahat",
    break_done: "Istirahat selesai.",
    resume_task: "Lanjut tugas",
    dnd_reminder: "Fokus jalan. Nyalakan DND dari pusat notifikasi.",
    open_settings: "Buka pengaturan",
    dnd_shortcut_hint: "Windows 11: Win + N. Windows 10: Win + A.",
    switch_title: "Pindah timer?",
    switch_body: "Timer \"{}\" masih jalan. Kalau pindah ke \"{}\", fokus tugas pertama terputus.",
    switch_confirm: "Pindah",
    switch_cancel: "Tetap di sini",
    history_empty: "Belum ada riwayat.",
    help_lines: &[
        "Mana yang dikerjakan dulu?",
        "Penting: ada dampaknya kalau nggak dikerjakan.",
        "Mendesak: ada tenggatnya.",
        "Penting & mendesak: kerjakan sekarang.",
        "Penting, nggak mendesak: jadwalkan.",
        "Nggak penting, mendesak: delegasikan.",
        "Nggak penting, nggak mendesak: buang.",
    ],
    philosophy_rows: &[
        ("P", "Pilih satu"),
        ("U", "Utamakan"),
        ("N", "Niatkan"),
        ("G", "Garap"),
        ("K", "Kurangi gangguan"),
        ("A", "Akhiri"),
        ("S", "Syukuri"),
    ],
    credit_lines: &[
        "Dibuat oleh",
        "Muhammad Nashiruddin Al-Asqalani",
        "Rust + egui. Tanpa WebView.",
        "Data disimpan di komputer ini.",
        "Terima kasih: Eisenhower, Pomodoro (Francesco Cirillo), egui.",
        "github.com/ASQAL90/Pungkas",
        "Lisensi MIT",
        "© 2026 Muhammad Nashiruddin Al-Asqalani",
    ],
};

pub static EN: Strings = Strings {
    app_name: "Pungkas",
    language: "Switch language",
    task: "Task",
    timer: "Timer",
    priority: "Priority",
    status: "Status",
    categories: ["Do now", "Schedule", "Delegate", "Delete / defer"],
    category_details: [
        "Important and urgent",
        "Important, not urgent",
        "Not important, urgent",
        "Not important, not urgent",
    ],
    minutes: "min",
    start: "Start",
    pause: "Pause",
    up: "Move up",
    down: "Move down",
    done: "Done",
    finished: "Done",
    empty_board: "No tasks yet. Add one.",
    history: "History",
    help: "Help",
    philosophy: "Philosophy",
    credits: "Credits",
    back: "Back",
    close: "Close",
    undo: "Undo",
    task_completed: "Task completed.",
    timer_up: "Time is up",
    finish_question: "Is the task \"{}\" finished?",
    untitled_task: "(untitled)",
    yes_finished: "Yes, finished",
    confirm_again: "Press again to confirm",
    confirm_hint: "The task has not been removed. Press once more to finish it.",
    not_yet: "Not yet",
    later: "Later",
    short_break_body: "Take a 10-minute break. Gather your intention, then continue.",
    long_break_body: "The timer ran out twice for this task. Take a longer break first.",
    start_break: "Start break",
    skip_break: "Skip",
    break_label: "Break",
    break_done: "Break is over.",
    resume_task: "Resume task",
    dnd_reminder: "Focus is running. Turn on DND from the notification center.",
    open_settings: "Open settings",
    dnd_shortcut_hint: "Windows 11: Win + N. Windows 10: Win + A.",
    switch_title: "Switch timer?",
    switch_body:
        "The timer for \"{}\" is still running. Switching to \"{}\" interrupts that focus.",
    switch_confirm: "Switch",
    switch_cancel: "Stay here",
    history_empty: "No history yet.",
    help_lines: &[
        "Which task comes first?",
        "Important: it has consequences if left undone.",
        "Urgent: it has a deadline.",
        "Important and urgent: do it now.",
        "Important, not urgent: schedule it.",
        "Not important, urgent: delegate it.",
        "Not important, not urgent: drop it.",
    ],
    philosophy_rows: &[
        ("P", "Pick one"),
        ("U", "Understand what matters most"),
        ("N", "Name the outcome"),
        ("G", "Give it full attention"),
        ("K", "Keep distractions away"),
        ("A", "Attain the goal"),
        ("S", "Show gratitude"),
    ],
    credit_lines: &[
        "Created by",
        "Muhammad Nashiruddin Al-Asqalani",
        "Rust + egui. No WebView.",
        "Data is stored on this computer.",
        "Acknowledgements: Eisenhower, Pomodoro (Francesco Cirillo), egui.",
        "github.com/ASQAL90/Pungkas",
        "MIT License",
        "© 2026 Muhammad Nashiruddin Al-Asqalani",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_toggles_between_id_and_en() {
        assert_eq!(Lang::Id.toggle(), Lang::En);
        assert_eq!(Lang::En.toggle(), Lang::Id);
        assert_eq!(Lang::default(), Lang::Id);
    }

    #[test]
    fn both_languages_have_complete_philosophy() {
        for strings in [&ID, &EN] {
            assert_eq!(strings.philosophy_rows.len(), 7);
            let acronym: String = strings
                .philosophy_rows
                .iter()
                .map(|(letter, _)| *letter)
                .collect();
            assert_eq!(acronym, "PUNGKAS");
            assert_eq!(strings.categories.len(), 4);
            assert_eq!(strings.category_details.len(), 4);
            assert!(!strings.dnd_reminder.is_empty());
            assert!(!strings.open_settings.is_empty());
            assert!(!strings.dnd_shortcut_hint.is_empty());
            assert!(!strings.switch_title.is_empty());
            assert_eq!(strings.switch_body.matches("{}").count(), 2);
            assert!(!strings.switch_confirm.is_empty());
            assert!(!strings.switch_cancel.is_empty());
        }
    }
}
