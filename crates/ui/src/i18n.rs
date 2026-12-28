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
    pub tagline: &'static str,
    pub board_sub: &'static str,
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
    pub dnd_auto: &'static str,
    pub dnd_auto_on: &'static str,
    pub dnd_auto_failed: &'static str,
    pub dnd_auto_hint: &'static str,
    pub open_settings: &'static str,
    pub dnd_shortcut_hint: &'static str,
    pub switch_title: &'static str,
    /// Contains two `{}` placeholders: the running task, then the new task.
    pub switch_body: &'static str,
    pub switch_confirm: &'static str,
    pub switch_cancel: &'static str,
    pub history_empty: &'static str,
    pub history_hint: &'static str,
    /// Contains one `{}` for the number of completed sessions.
    pub history_count: &'static str,
    pub history_planned: &'static str,
    pub history_focused: &'static str,
    pub settings: &'static str,
    pub settings_intro: &'static str,
    pub close_to_tray: &'static str,
    pub close_to_tray_hint: &'static str,
    pub start_with_windows: &'static str,
    pub start_with_windows_hint: &'static str,
    pub start_with_windows_failed: &'static str,
    pub update_title: &'static str,
    pub update_checking: &'static str,
    /// Contains one `{}` for the running version.
    pub update_current: &'static str,
    /// Contains one `{}` for the new version.
    pub update_available: &'static str,
    pub update_download: &'static str,
    /// Contains one `{}` for the new version.
    pub update_downloading: &'static str,
    pub update_ready: &'static str,
    pub update_restart: &'static str,
    pub update_failed: &'static str,
    pub update_apply_failed: &'static str,
    pub update_check: &'static str,
    pub update_note: &'static str,
    /// Contains one `{}` for the running version.
    pub update_version: &'static str,
    pub update_auto: &'static str,
    pub update_auto_hint: &'static str,
    /// Contains one `{}` for the ignored version.
    pub update_ignored: &'static str,
    pub data_title: &'static str,
    /// Contains one `{}` for the number of saved sessions.
    pub data_history_count: &'static str,
    pub data_clear_history: &'static str,
    pub data_clear_history_confirm: &'static str,
    pub data_clear_history_done: &'static str,
    pub data_clear_history_failed: &'static str,
    pub data_clear_cache: &'static str,
    pub data_cache_hint: &'static str,
    pub data_cache_done: &'static str,
    pub data_cache_failed: &'static str,
    pub data_cache_blocked: &'static str,
    pub update_dialog_title: &'static str,
    /// Contains two `{}` placeholders: the running version, then the new one.
    pub update_dialog_versions: &'static str,
    pub update_notes: &'static str,
    pub update_notes_empty: &'static str,
    pub update_now: &'static str,
    pub update_later: &'static str,
    pub update_ignore: &'static str,
    pub update_all_notes: &'static str,
    pub tray_note: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub bg_desk: &'static str,
    pub bg_arc: &'static str,
    pub drag_hint: &'static str,
    pub finish_confirm_title: &'static str,
    /// Contains one `{}` for the task title.
    pub finish_confirm_body: &'static str,
    pub finish_confirm_yes: &'static str,
    pub finish_confirm_cancel: &'static str,
    pub history_all_dates: &'static str,
    pub history_date_filter: &'static str,
    pub history_empty_day: &'static str,
    pub history_copy: &'static str,
    pub history_export: &'static str,
    /// Contains one `{}` for the number of copied entries.
    pub history_copied: &'static str,
    pub history_exported: &'static str,
    pub history_export_failed: &'static str,
    /// Contains two `{}` placeholders: the current page, then the page count.
    pub history_page: &'static str,
    pub history_previous: &'static str,
    pub history_next: &'static str,
    pub history_calendar: &'static str,
    pub history_export_hint: &'static str,
    /// Legend under the calendar for days with completed sessions.
    pub history_marker_hint: &'static str,
    pub history_prev_month: &'static str,
    pub history_next_month: &'static str,
    /// Monday-first short weekday labels for the calendar.
    pub weekdays: [&'static str; 7],
    pub months: [&'static str; 12],
    pub help_intro: &'static str,
    pub help_category_bodies: [&'static str; 4],
    pub help_title: &'static str,
    pub help_lines: &'static [&'static str],
    pub philosophy_intro: &'static str,
    pub philosophy_rows: &'static [(&'static str, &'static str)],
    pub philosophy_details: &'static [&'static str],
    pub philosophy_note: &'static str,
    pub name_origin_title: &'static str,
    pub name_origin_body: &'static [&'static str],
    pub name_origin_source: &'static str,
    pub credit_created_by: &'static str,
    pub credit_name: &'static str,
    pub credit_tech: &'static str,
    pub credit_data: &'static str,
    pub credit_thanks: &'static str,
    pub credit_link: &'static str,
    pub credit_contact: &'static str,
    pub credit_email: &'static str,
    pub credit_linkedin: &'static str,
    pub credit_license: &'static str,
    pub licenses: &'static str,
    pub licenses_intro: &'static str,
    pub license_items: &'static [(&'static str, &'static str)],
    pub teams_tutorial_title: &'static str,
    /// Contains two `{}` placeholders: current step, then total steps.
    pub teams_tutorial_progress: &'static str,
    pub teams_tutorial_titles: [&'static str; 4],
    pub teams_tutorial_bodies: [&'static str; 4],
    pub teams_tutorial_open: &'static str,
    pub teams_tutorial_auto: &'static str,
    pub teams_tutorial_auto_busy: &'static str,
    pub teams_tutorial_auto_failed: &'static str,
    pub teams_tutorial_auto_error: &'static str,
    pub teams_tutorial_auto_not_running: &'static str,
    pub teams_tutorial_back: &'static str,
    pub teams_tutorial_next: &'static str,
    pub teams_tutorial_finish: &'static str,
    pub teams_tutorial_note: &'static str,
    pub teams_warn_title: &'static str,
    pub teams_warn_body: &'static str,
    pub teams_warn_continue: &'static str,
    pub teams_warn_delay: &'static str,
}

pub static ID: Strings = Strings {
    app_name: "Pungkas",
    tagline: "Papan fokus",
    board_sub: "Isi tugas, pilih durasi, tekan mulai. Beres? Tekan selesai.",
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
        "Penting + Nggak mendesak",
        "Nggak penting + Mendesak",
        "Nggak penting + Nggak mendesak",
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
    dnd_reminder: "Fokus jalan. Nyalakan DND.",
    dnd_auto: "Otomatis",
    dnd_auto_on: "DND dan notifikasi sudah diatur selama fokus.",
    dnd_auto_failed: "DND atau pengaturan notifikasi belum aktif.",
    dnd_auto_hint: "Eksperimental. Pakai API quiet hours yang nggak resmi.",
    open_settings: "Buka pengaturan",
    dnd_shortcut_hint: "Windows 11: Win + N. Windows 10: Win + A.",
    switch_title: "Pindah timer?",
    switch_body: "Timer \"{}\" masih jalan. Kalau pindah ke \"{}\", fokus tugas pertama terputus.",
    switch_confirm: "Pindah",
    switch_cancel: "Tetap di sini",
    history_empty: "Belum ada riwayat.",
    history_hint: "Terbaru di atas. Hanya 5 detik pertama yang bisa dibatalkan.",
    history_count: "{} sesi",
    history_planned: "rencana",
    history_focused: "fokus",
    settings: "Pengaturan",
    settings_intro: "Perilaku jendela.",
    close_to_tray: "Tutup jendela ke tray",
    close_to_tray_hint: "Jendela disembunyikan dari taskbar. Buka lagi lewat ikon tray.",
    start_with_windows: "Jalankan saat Windows menyala",
    start_with_windows_hint: "Pungkas dibuka otomatis setiap login. Nggak perlu hak administrator.",
    start_with_windows_failed: "Nggak bisa mengubah startup Windows. Coba lagi.",
    update_title: "Pembaruan",
    update_checking: "Memeriksa pembaruan…",
    update_current: "Sudah versi terbaru ({}).",
    update_available: "Versi {} tersedia.",
    update_download: "Unduh dan pasang",
    update_downloading: "Mengunduh {}…",
    update_ready: "Siap dipasang. Mulai ulang untuk memperbarui.",
    update_restart: "Mulai ulang",
    update_failed: "Nggak bisa memeriksa pembaruan. Coba lagi.",
    update_apply_failed: "Nggak bisa memasang pembaruan.",
    update_check: "Periksa pembaruan",
    update_note: "Diperiksa dari GitHub. Tanpa telemetri, tanpa data pribadi.",
    update_version: "Versi saat ini {}",
    update_auto: "Periksa pembaruan otomatis",
    update_auto_hint: "Saat aplikasi dibuka dan setiap 24 jam.",
    update_ignored: "Versi {} diabaikan.",
    data_title: "Data",
    data_history_count: "{} sesi tersimpan.",
    data_clear_history: "Hapus riwayat",
    data_clear_history_confirm: "Yakin hapus?",
    data_clear_history_done: "Riwayat dihapus.",
    data_clear_history_failed: "Nggak bisa menyimpan riwayat. Dicoba lagi.",
    data_clear_cache: "Bersihkan cache",
    data_cache_hint: "Log dan unduhan sementara.",
    data_cache_done: "Cache dibersihkan.",
    data_cache_failed: "Nggak bisa membersihkan cache.",
    data_cache_blocked: "Cache dipakai pembaruan yang belum selesai.",
    update_dialog_title: "Pembaruan tersedia",
    update_dialog_versions: "{} » {}",
    update_notes: "Apa yang baru",
    update_notes_empty: "Catatan rilis nggak tersedia.",
    update_now: "Perbarui sekarang",
    update_later: "Nanti",
    update_ignore: "Abaikan versi ini",
    update_all_notes: "Lihat semua catatan rilis",
    tray_note: "Ikon tray aktif selama Pungkas berjalan. Menunya berisi Buka dan Keluar.",
    theme_light: "Mode terang",
    theme_dark: "Mode gelap",
    bg_desk: "Latar meja kertas",
    bg_arc: "Latar lengkung fokus",
    drag_hint: "Seret untuk memindah prioritas",
    finish_confirm_title: "Selesaikan tugas?",
    finish_confirm_body: "Tugas \"{}\" akan dicatat di riwayat dan dikosongkan dari papan.",
    finish_confirm_yes: "Ya, selesaikan",
    finish_confirm_cancel: "Batal",
    history_all_dates: "Semua tanggal",
    history_date_filter: "Pilih tanggal",
    history_empty_day: "Belum ada riwayat pada tanggal ini.",
    history_copy: "Salin",
    history_export: "Ekspor CSV",
    history_copied: "{} entri disalin.",
    history_exported: "CSV disimpan.",
    history_export_failed: "Nggak bisa menyimpan CSV.",
    history_page: "{} / {}",
    history_previous: "Halaman sebelumnya",
    history_next: "Halaman berikutnya",
    history_calendar: "Kalender",
    history_export_hint: "Mengikuti filter tanggal.",
    history_marker_hint: "Ada riwayat",
    history_prev_month: "Bulan sebelumnya",
    history_next_month: "Bulan berikutnya",
    weekdays: ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"],
    months: [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ],
    help_intro: "Mana yang dikerjakan dulu? Lihat empat kotak.",
    help_category_bodies: [
        "Penting + mendesak. Ada dampak, ada tenggat.",
        "Penting, nggak mendesak. Beri waktu sendiri.",
        "Nggak penting, mendesak. Cari yang bisa bantu.",
        "Nggak penting, nggak mendesak. Buang.",
    ],
    help_title: "Cara pakai",
    help_lines: &[
        "Isi satu tugas per baris. Maks 60 karakter.",
        "Pilih durasi 30–120 menit. Tekan tombol mulai.",
        "Hanya satu timer jalan. Mulai yang lain, ada peringatan dulu.",
        "Tekan Selesai kalau beres. Konfirmasi dulu, lalu ada 5 detik untuk membatalkan.",
        "Timer habis? Konfirmasi selesai, atau istirahat 10 menit dulu.",
        "Dua timer habis untuk tugas yang sama: tawaran istirahat 20 atau 30 menit.",
        "Seret titik di kiri baris untuk memindah prioritas. Panah atas dan bawah tetap bisa dipakai.",
    ],
    philosophy_intro: "PUNGKAS: tujuh langkah singkat.",
    philosophy_rows: &[
        ("P", "Pilih satu"),
        ("U", "Utamakan"),
        ("N", "Niatkan"),
        ("G", "Garap"),
        ("K", "Kurangi gangguan"),
        ("A", "Akhiri"),
        ("S", "Syukuri"),
    ],
    philosophy_details: &[
        "Satu tugas dulu. Jangan buka semuanya.",
        "Yang paling berdampak, kerjakan lebih dulu.",
        "Tulis hasil yang jelas. Bukan cuma \"kerja\".",
        "Mulai timer. Kerjakan sampai timer habis.",
        "Tutup tab, matikan notifikasi.",
        "Kalau cukup, hentikan. Jangan tambah.",
        "Selesai satu. Berhenti sebentar, hargai itu.",
    ],
    philosophy_note: "P-U-N-G-K-A-S adalah jembatan keledai untuk cara kerja, bukan arti harfiah.",
    name_origin_title: "Asal nama",
    name_origin_body: &[
        "Pungkas berasal dari bahasa Jawa. KBBI mencatat memungkasi berarti mengakhiri, dan pungkasan berarti yang terakhir. Artinya sederhana: selesai, tuntas, sampai titik akhir.",
        "P-U-N-G-K-A-S adalah jembatan keledai untuk cara kerja, bukan arti harfiahnya.",
    ],
    name_origin_source: "Sumber: KBBI VI Daring dan Kamus Bahasa Jawa–Indonesia (KBJI), Balai Bahasa DIY.",
    credit_created_by: "Dibuat oleh",
    credit_name: "Muhammad Nashiruddin Al-Asqalani",
    credit_tech: "Rust + egui. Tanpa WebView.",
    credit_data: "Data disimpan di komputer ini. Tanpa telemetri. Jaringan hanya untuk memeriksa pembaruan.",
    credit_thanks: "Terima kasih: Eisenhower, Pomodoro (Francesco Cirillo), egui.",
    credit_link: "github.com/ASQAL90/Pungkas",
    credit_contact: "Kontak",
    credit_email: "madinalani@gmail.com",
    credit_linkedin: "linkedin.com/in/madinalani",
    credit_license: "Lisensi MIT. © 2026 Muhammad Nashiruddin Al-Asqalani.",
    licenses: "Lisensi pihak ketiga",
    licenses_intro: "Teks lengkap ada di LICENSE dan THIRD_PARTY_NOTICES di repositori.",
    license_items: &[
        ("egui / eframe / epaint", "MIT OR Apache-2.0"),
        ("serde / serde_json", "MIT OR Apache-2.0"),
        ("chrono", "MIT OR Apache-2.0"),
        ("thiserror", "MIT OR Apache-2.0"),
        ("windows / windows-core", "MIT OR Apache-2.0"),
        ("tray-icon / muda", "MIT OR Apache-2.0"),
        ("Rust standard library", "MIT OR Apache-2.0"),
    ],
    teams_tutorial_title: "Atur Teams sekali saja",
    teams_tutorial_progress: "Langkah {} dari {}",
    teams_tutorial_titles: [
        "Kenapa perlu diatur di Teams?",
        "Buka Settings di Teams",
        "Pilih Notifications and activity",
        "Aktifkan toggle DND Teams",
    ],
    teams_tutorial_bodies: [
        "New Teams memakai notifikasi sendiri. Pungkas sudah menyalakan DND dan mematikan notifikasi Windows, tapi Teams tetap bisa bunyi kalau toggle DND di dalam Teams mati. Nyalakan sekali di sini; setelah itu Pungkas bisa menahan notifikasinya tiap timer jalan.",
        "Buka Microsoft Teams. Klik tombol tiga titik (Settings and more) di kanan atas, lalu pilih Settings.",
        "Di panel kiri Settings, pilih Notifications and activity (ikon lonceng).",
        "Di bagian General, nyalakan \"When Windows Do not disturb is on, don't show Teams notifications\". Biarkan On; efeknya hanya aktif saat DND Windows menyala.",
    ],
    teams_tutorial_open: "Buka Teams",
    teams_tutorial_auto: "Aktifkan otomatis",
    teams_tutorial_auto_busy: "Mengaktifkan…",
    teams_tutorial_auto_failed: "Pungkas tidak menemukan pilihan DND di Teams. Tampilan Teams mungkin berubah; ikuti langkah manual di bawah.",
    teams_tutorial_auto_error: "Pungkas gagal mengubah pilihan DND di Teams. Coba lagi atau ikuti langkah manual di bawah.",
    teams_tutorial_auto_not_running: "Microsoft Teams tidak sedang berjalan. Buka Teams dulu, lalu coba lagi.",
    teams_tutorial_back: "Kembali",
    teams_tutorial_next: "Lanjut",
    teams_tutorial_finish: "Selesai",
    teams_tutorial_note: "Tanpa tombol otomatis, Pungkas hanya memandu. Toggle di Teams tetap kamu yang menekan.",
    teams_warn_title: "Teams mungkin masih berbunyi",
    teams_warn_body: "Pengaturan Jangan Ganggu di Teams belum terkonfirmasi aktif. Teams mungkin masih menampilkan notifikasi selama timer berjalan. Tetap mulai timer?",
    teams_warn_continue: "Lanjut mulai timer",
    teams_warn_delay: "Tunda dulu",
};

pub static EN: Strings = Strings {
    app_name: "Pungkas",
    tagline: "Focus board",
    board_sub: "Fill in a task, pick a duration, press start. Done? Press finish.",
    language: "Switch language",
    task: "Task",
    timer: "Timer",
    priority: "Prio",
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
    done: "Finish",
    finished: "Finished",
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
    dnd_reminder: "Focus is running. Turn on DND.",
    dnd_auto: "Automatic",
    dnd_auto_on: "DND and notifications are set for this focus session.",
    dnd_auto_failed: "DND or notification settings are not active.",
    dnd_auto_hint: "Experimental. Uses the undocumented quiet hours API.",
    open_settings: "Open settings",
    dnd_shortcut_hint: "Windows 11: Win + N. Windows 10: Win + A.",
    switch_title: "Switch timer?",
    switch_body:
        "The timer for \"{}\" is still running. Switching to \"{}\" interrupts that focus.",
    switch_confirm: "Switch",
    switch_cancel: "Stay here",
    history_empty: "No history yet.",
    history_hint: "Newest first. Only the first 5 seconds can be undone.",
    history_count: "{} sessions",
    history_planned: "planned",
    history_focused: "focused",
    settings: "Settings",
    settings_intro: "Window behaviour.",
    close_to_tray: "Close window to tray",
    close_to_tray_hint: "The window is hidden from the taskbar. Restore it from the tray icon.",
    start_with_windows: "Run at Windows startup",
    start_with_windows_hint: "Pungkas opens automatically at sign-in. Administrator rights are not required.",
    start_with_windows_failed: "Windows startup could not be changed. Please try again.",
    update_title: "Updates",
    update_checking: "Checking for updates…",
    update_current: "You are on the latest version ({}).",
    update_available: "Version {} is available.",
    update_download: "Download and install",
    update_downloading: "Downloading {}…",
    update_ready: "Ready to install. Restart to update.",
    update_restart: "Restart",
    update_failed: "Could not check for updates. Try again.",
    update_apply_failed: "Could not install the update.",
    update_check: "Check for updates",
    update_note: "Checked from GitHub. No telemetry, no personal data.",
    update_version: "Current version {}",
    update_auto: "Check for updates automatically",
    update_auto_hint: "At launch and every 24 hours.",
    update_ignored: "Version {} is ignored.",
    data_title: "Data",
    data_history_count: "{} sessions stored.",
    data_clear_history: "Delete history",
    data_clear_history_confirm: "Delete all?",
    data_clear_history_done: "History deleted.",
    data_clear_history_failed: "Could not save the history. Retrying.",
    data_clear_cache: "Clear cache",
    data_cache_hint: "Logs and temporary downloads.",
    data_cache_done: "Cache cleared.",
    data_cache_failed: "Could not clear the cache.",
    data_cache_blocked: "The cache is held by an update that is not finished.",
    update_dialog_title: "Update available",
    update_dialog_versions: "{} » {}",
    update_notes: "What is new",
    update_notes_empty: "Release notes are not available.",
    update_now: "Update now",
    update_later: "Later",
    update_ignore: "Ignore this version",
    update_all_notes: "View all release notes",
    tray_note: "The tray icon stays active while Pungkas runs. Its menu offers Open and Quit.",
    theme_light: "Light mode",
    theme_dark: "Dark mode",
    bg_desk: "Paper desk background",
    bg_arc: "Focus arc background",
    drag_hint: "Drag to change priority",
    finish_confirm_title: "Finish this task?",
    finish_confirm_body: "The task \"{}\" will be recorded in history and cleared from the board.",
    finish_confirm_yes: "Yes, finish",
    finish_confirm_cancel: "Cancel",
    history_all_dates: "All dates",
    history_date_filter: "Choose a date",
    history_empty_day: "No history on this date.",
    history_copy: "Copy",
    history_export: "Export CSV",
    history_copied: "{} entries copied.",
    history_exported: "CSV saved.",
    history_export_failed: "Could not save the CSV.",
    history_page: "{} / {}",
    history_previous: "Previous page",
    history_next: "Next page",
    history_calendar: "Calendar",
    history_export_hint: "Follows the date filter.",
    history_marker_hint: "Has history",
    history_prev_month: "Previous month",
    history_next_month: "Next month",
    weekdays: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    help_intro: "Which task comes first? Look at the four boxes.",
    help_category_bodies: [
        "Important and urgent. It has impact and a deadline.",
        "Important, not urgent. Give it its own time.",
        "Not important, urgent. Find someone who can help.",
        "Not important, not urgent. Drop it.",
    ],
    help_title: "How to use",
    help_lines: &[
        "Enter one task per row. Maximum 60 characters.",
        "Choose a duration from 30 to 120 minutes. Press Start to begin.",
        "Only one timer runs. Starting another asks for confirmation first.",
        "Press Finish when the task is done. Confirm first, then you have 5 seconds to undo.",
        "Time is up? Confirm completion, or take a 10-minute break first.",
        "Two expired timers for the same task offer a 20 or 30 minute break.",
        "Drag the dots at the left of a row to change priority. The arrow buttons still work.",
    ],
    philosophy_intro: "PUNGKAS: seven short steps.",
    philosophy_rows: &[
        ("P", "Pick one"),
        ("U", "Understand what matters most"),
        ("N", "Name the outcome"),
        ("G", "Give it full attention"),
        ("K", "Keep distractions away"),
        ("A", "Attain the goal"),
        ("S", "Show gratitude"),
    ],
    philosophy_details: &[
        "Choose a single task. Do not open everything.",
        "Do the task with the greatest impact first.",
        "Write a clear result, not merely \"work\".",
        "Start the timer. Work until it ends.",
        "Close tabs and silence notifications.",
        "When it is enough, stop. Do not add more.",
        "One task is done. Pause and acknowledge it.",
    ],
    philosophy_note: "P-U-N-G-K-A-S is a working mnemonic, not the literal meaning.",
    name_origin_title: "Name origin",
    name_origin_body: &[
        "Pungkas comes from Javanese. KBBI records memungkasi as \"to end\" and pungkasan as \"the last\". The meaning is simple: finished, complete, brought to an end.",
        "P-U-N-G-K-A-S is a working mnemonic for the workflow, not the literal meaning.",
    ],
    name_origin_source: "Sources: KBBI VI Daring and the Javanese–Indonesian Dictionary (KBJI), Balai Bahasa DIY.",
    credit_created_by: "Created by",
    credit_name: "Muhammad Nashiruddin Al-Asqalani",
    credit_tech: "Rust + egui. No WebView.",
    credit_data: "Data is stored on this computer. No telemetry. The network is used only to check for updates.",
    credit_thanks: "Acknowledgements: Eisenhower, Pomodoro (Francesco Cirillo), egui.",
    credit_link: "github.com/ASQAL90/Pungkas",
    credit_contact: "Contact",
    credit_email: "madinalani@gmail.com",
    credit_linkedin: "linkedin.com/in/madinalani",
    credit_license: "MIT License. © 2026 Muhammad Nashiruddin Al-Asqalani.",
    licenses: "Third-party licenses",
    licenses_intro: "Full texts are in LICENSE and THIRD_PARTY_NOTICES in the repository.",
    license_items: &[
        ("egui / eframe / epaint", "MIT OR Apache-2.0"),
        ("serde / serde_json", "MIT OR Apache-2.0"),
        ("chrono", "MIT OR Apache-2.0"),
        ("thiserror", "MIT OR Apache-2.0"),
        ("windows / windows-core", "MIT OR Apache-2.0"),
        ("tray-icon / muda", "MIT OR Apache-2.0"),
        ("Rust standard library", "MIT OR Apache-2.0"),
    ],
    teams_tutorial_title: "Set up Teams once",
    teams_tutorial_progress: "Step {} of {}",
    teams_tutorial_titles: [
        "Why change a setting in Teams?",
        "Open Settings in Teams",
        "Choose Notifications and activity",
        "Turn on the Teams DND toggle",
    ],
    teams_tutorial_bodies: [
        "New Teams uses its own notifications. Pungkas already turns on DND and disables Windows notifications, but Teams can still make noise while its own DND toggle is off. Enable it once here; after that Pungkas can keep Teams quiet during every timer.",
        "Open Microsoft Teams. Click the three-dot menu (Settings and more) at the top right, then choose Settings.",
        "In the left Settings panel, choose Notifications and activity (the bell icon).",
        "Under General, turn on \"When Windows Do not disturb is on, don't show Teams notifications\". Leave it On; it only takes effect while Windows DND is on.",
    ],
    teams_tutorial_open: "Open Teams",
    teams_tutorial_auto: "Enable automatically",
    teams_tutorial_auto_busy: "Enabling…",
    teams_tutorial_auto_failed: "Pungkas couldn't find the DND option in Teams. Teams may have changed its layout; follow the manual steps below.",
    teams_tutorial_auto_error: "Pungkas couldn't change the DND option in Teams. Try again or follow the manual steps below.",
    teams_tutorial_auto_not_running: "Microsoft Teams isn't running. Open Teams first, then try again.",
    teams_tutorial_back: "Back",
    teams_tutorial_next: "Next",
    teams_tutorial_finish: "Finish",
    teams_tutorial_note: "Without the automatic button, Pungkas only guides you. You still press the toggle inside Teams.",
    teams_warn_title: "Teams may still notify you",
    teams_warn_body: "Teams' Do Not Disturb setting is not confirmed active yet. Teams may still show notifications while the timer runs. Start the timer anyway?",
    teams_warn_continue: "Continue timer",
    teams_warn_delay: "Postpone",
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
            assert_eq!(strings.philosophy_details.len(), 7);
            let acronym: String = strings
                .philosophy_rows
                .iter()
                .map(|(letter, _)| *letter)
                .collect();
            assert_eq!(acronym, "PUNGKAS");
            assert_eq!(strings.categories.len(), 4);
            assert_eq!(strings.category_details.len(), 4);
            assert_eq!(strings.help_category_bodies.len(), 4);
            assert!(!strings.dnd_reminder.is_empty());
            assert!(!strings.dnd_auto.is_empty());
            assert!(!strings.dnd_auto_on.is_empty());
            assert!(!strings.dnd_auto_failed.is_empty());
            assert!(!strings.open_settings.is_empty());
            assert!(!strings.dnd_shortcut_hint.is_empty());
            assert!(!strings.start_with_windows.is_empty());
            assert!(!strings.start_with_windows_hint.is_empty());
            assert!(!strings.start_with_windows_failed.is_empty());
            assert!(!strings.update_title.is_empty());
            assert!(!strings.update_checking.is_empty());
            assert_eq!(strings.update_current.matches("{}").count(), 1);
            assert_eq!(strings.update_available.matches("{}").count(), 1);
            assert_eq!(strings.update_downloading.matches("{}").count(), 1);
            assert!(!strings.update_download.is_empty());
            assert!(!strings.update_ready.is_empty());
            assert!(!strings.update_restart.is_empty());
            assert!(!strings.update_failed.is_empty());
            assert!(!strings.update_apply_failed.is_empty());
            assert!(!strings.update_check.is_empty());
            assert!(!strings.update_note.is_empty());
            assert_eq!(strings.update_version.matches("{}").count(), 1);
            assert!(!strings.update_auto.is_empty());
            assert!(!strings.update_auto_hint.is_empty());
            assert_eq!(strings.update_ignored.matches("{}").count(), 1);
            assert!(!strings.data_title.is_empty());
            assert_eq!(strings.data_history_count.matches("{}").count(), 1);
            assert!(!strings.data_clear_history.is_empty());
            assert!(!strings.data_clear_history_confirm.is_empty());
            assert!(!strings.data_clear_history_done.is_empty());
            assert!(!strings.data_clear_history_failed.is_empty());
            assert!(!strings.data_clear_cache.is_empty());
            assert!(!strings.data_cache_hint.is_empty());
            assert!(!strings.data_cache_done.is_empty());
            assert!(!strings.data_cache_failed.is_empty());
            assert!(!strings.data_cache_blocked.is_empty());
            assert!(!strings.update_dialog_title.is_empty());
            assert_eq!(strings.update_dialog_versions.matches("{}").count(), 2);
            assert!(!strings.update_notes.is_empty());
            assert!(!strings.update_notes_empty.is_empty());
            assert!(!strings.update_now.is_empty());
            assert!(!strings.update_later.is_empty());
            assert!(!strings.update_ignore.is_empty());
            assert!(!strings.update_all_notes.is_empty());
            assert!(!strings.drag_hint.is_empty());
            assert_eq!(strings.finish_confirm_body.matches("{}").count(), 1);
            assert!(!strings.history_all_dates.is_empty());
            assert_eq!(strings.history_page.matches("{}").count(), 2);
            assert_eq!(strings.history_copied.matches("{}").count(), 1);
            assert!(!strings.history_export_hint.is_empty());
            assert!(!strings.history_marker_hint.is_empty());
            assert!(!strings.history_prev_month.is_empty());
            assert!(!strings.history_next_month.is_empty());
            assert_eq!(strings.weekdays.len(), 7);
            assert_eq!(strings.months.len(), 12);
            assert!(!strings.credit_contact.is_empty());
            assert!(strings.credit_email.contains('@'));
            assert!(strings.credit_linkedin.contains("linkedin.com"));
            assert!(!strings.switch_title.is_empty());
            assert_eq!(strings.switch_body.matches("{}").count(), 2);
            assert_eq!(strings.teams_tutorial_progress.matches("{}").count(), 2);
            assert_eq!(strings.teams_tutorial_titles.len(), 4);
            assert_eq!(strings.teams_tutorial_bodies.len(), 4);
            assert!(!strings.teams_tutorial_title.is_empty());
            assert!(!strings.teams_tutorial_open.is_empty());
            assert!(!strings.teams_tutorial_auto.is_empty());
            assert!(!strings.teams_tutorial_auto_busy.is_empty());
            assert!(!strings.teams_tutorial_auto_failed.is_empty());
            assert!(!strings.teams_tutorial_auto_error.is_empty());
            assert!(!strings.teams_tutorial_auto_not_running.is_empty());
            assert!(!strings.teams_warn_title.is_empty());
            assert!(!strings.teams_warn_body.is_empty());
            assert!(!strings.teams_warn_continue.is_empty());
            assert!(!strings.teams_warn_delay.is_empty());
            assert!(!strings.switch_confirm.is_empty());
            assert!(!strings.switch_cancel.is_empty());
            assert!(!strings.help_intro.is_empty());
            assert!(!strings.help_title.is_empty());
            assert!(!strings.philosophy_intro.is_empty());
            assert!(!strings.philosophy_note.is_empty());
        }
    }

    #[test]
    fn name_origin_names_javanese_and_kbbi() {
        for strings in [&ID, &EN] {
            assert!(!strings.name_origin_title.is_empty());
            assert!(strings.name_origin_body.len() >= 2);
            assert!(strings
                .name_origin_body
                .iter()
                .any(|line| line.contains("Jawa") || line.contains("Javanese")));
            assert!(strings.name_origin_source.contains("KBBI"));
            assert!(strings.name_origin_source.contains("KBJI"));
        }
    }

    #[test]
    fn credits_list_the_project_and_licenses() {
        for strings in [&ID, &EN] {
            assert!(strings.credit_link.contains("Pungkas"));
            assert!(!strings.credit_license.is_empty());
            assert!(!strings.license_items.is_empty());
            assert!(strings
                .license_items
                .iter()
                .any(|(name, _)| name.contains("egui")));
        }
    }
}
