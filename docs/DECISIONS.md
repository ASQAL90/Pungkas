# Catatan keputusan

Dokumen ini mencatat keputusan yang menyimpang dari PRD atau yang PRD serahkan
ke implementasi. Ditulis singkat supaya bisa dicek lagi nanti.

## Stack dan versi

- **eframe / egui 0.37.0** (rilis stabil terbaru saat scaffold). API 0.37
  memakai `eframe::App::ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)`,
  bukan `update`. Tes headless memakai `egui::Context::run_ui` /
  `egui_kittest::Harness::new_ui`.
- **Rust edition 2021**, stable. `egui_kittest 0.37.0` menarik `kittest 0.5.0`
  untuk tes UI tanpa jendela.
- **Tiga crate**: `pungkas-core` (murni), `pungkas-ui` (egui), `pungkas-app`
  (shell eframe). `eframe` hanya dependency `cfg(windows)`; di OS lain
  `pungkas-app` mencetak pesan dan keluar. CI Linux tetap bisa menguji core + UI.
- Dependensi tray/hotkey/notifikasi belum ditambahkan. Versi yang dicek:
  `tray-icon 0.27.0`, `global-hotkey 0.10.0`. Akan masuk di milestone jendela.

## Data dan waktu

- **Lokasi data:** `%APPDATA%\Pungkas\`, bukan `FocusBoard` seperti contoh PRD.
  Nama aplikasi sudah final, jadi folder mengikuti nama aplikasi.
- **Timer disimpan sebagai timestamp akhir** (`ends_at_unix_ms`), bukan jumlah
  tick. Sisa waktu dihitung dari `ends_at - now`, lalu di-clamp ke nol. Ini
  memperbaiki sleep/wake dan frame yang terlewat. Tes `long_sleep_jump_*`
  mengunci perilaku ini.
- **Satu timer berjalan.** Mulai timer lain menjeda timer sebelumnya. Timer yang
  dijeda tetap di slotnya.
- **Fokus dihitung dari durasi rencana dikurangi sisa**, dibulatkan ke bawah per
  menit. Timer `Idle` dihitung 0 menit.
- **Riwayat dikerjakan sekarang**, bukan milestone terpisah. Permintaan pengguna
  mengalahkan urutan PRD §15.4. Batas 5000 entri; undo 5 detik menghapus entri
  riwayat terbaru, bukan hanya mengembalikan slot.
- **Undo hanya untuk tugas terakhir.** Menyelesaikan tugas lain mengganti target
  undo. Ini mencegah penghapusan entri riwayat yang salah.
- **Judul kosong** boleh punya timer, tetapi ✓ nonaktif jika judul kosong dan
  tidak ada timer berjalan (mengikuti PRD §5.1).

## Alur selesai dan istirahat

Permintaan pengguna menambah alur setelah timer habis. PRD belum mengaturnya.

- **Timer habis tidak menghapus tugas.** Timer berhenti di nol, baris tetap
  "Selesai", lalu popup bertanya apakah tugas itu sudah selesai.
- **Selesai butuh dua tekanan.** Tekanan pertama hanya mengubah tombol menjadi
  warna aksen dan menampilkan petunjuk. Tekanan kedua mengakhiri tugas, mencatat
  riwayat, dan mengosongkan slot. Tugas tidak hilang di antara dua tekanan.
- **✓ pada timer yang sudah habis membuka popup yang sama**, bukan langsung
  menghapus. ✓ pada tugas idle/berjalan tetap menyelesaikan langsung.
- **Belum selesai berarti istirahat 10 menit.** Tujuannya mengumpulkan niat dan
  fokus sebelum melanjutkan tugas yang sama.
- **Dua sesi habis berturut-turut untuk tugas yang sama di hari lokal yang sama**
  menawarkan istirahat 20 atau 30 menit. Hitungan disimpan per hari + judul tugas;
  selesai, ganti judul, atau ganti hari mereset hitungan.
- **Istirahat adalah timer global**, bukan slot kesembilan, dan tampil sebagai
  banner di atas papan. "Lanjut tugas" memulai ulang tugas yang sama dari durasi
  penuh. Memulai tugas lain membatalkan istirahat.
- Durasi istirahat dikunci oleh jenis tawaran: tawaran pendek selalu 10 menit;
  tawaran panjang hanya menerima 20 atau 30 menit.
- **Pindah timer butuh peringatan.** Menekan ▶ di slot lain saat satu timer
  berjalan membuka dialog yang menyebut tugas lama dan tugas baru. Timer lama
  tetap berjalan sampai pengguna memilih "Pindah". "Tetap di sini" tidak
  mengubah apa pun. Pindah timer adalah sinyal distraksi, jadi tidak boleh
  terjadi diam-diam. Kalau timer lama habis, permintaan pindah dibatalkan dan
  alur selesai yang menang.

## Bahasa

- Indonesia default, Inggris opsional, satu tombol toggle. Tidak ada bahasa
  ketiga.
- Indonesia memakai "nggak", tanpa "Anda", kalimat pendek.
- Inggris formal: tanpa kontraksi, tanpa seru.
- Akronim PUNGKAS berbeda isi tetapi sama huruf:
  - ID: Pilih satu, Utamakan, Niatkan, Garap, Kurangi gangguan, Akhiri, Syukuri.
  - EN: Pick one, Understand what matters most, Name the outcome, Give it full
    attention, Keep distractions away, Attain the goal, Show gratitude.
- Istilah papan memakai istilah PRD apa adanya: Lakukan sekarang, Jadwalkan,
  Delegasikan, Hapus / tunda.

## Jendela dan z-order

- Target: widget di atas wallpaper, **di bawah jendela lain**, tidak topmost,
  tidak muncul di taskbar/Alt+Tab secara default.
- Rencana: `WindowLevel::AlwaysOnBottom` + `decorations(false)`, lalu Win32
  `WS_EX_TOOLWINDOW` dan `SetWindowPos(HWND_BOTTOM, SWP_NOACTIVATE)`.
- Saat widget kehilangan fokus, turunkan lagi ke bawah. Jika subclassing
  `WM_ACTIVATE` terlalu rapuh, fallback memeriksa z-order tiap 500 ms saat tidak
  fokus.
- "Show Desktop" (Win+D) adalah best effort. Kalau z-order saja tidak cukup,
  evaluasi parent ke `WorkerW`. Jangan pernah memakai topmost sebagai solusi.

## Do Not Disturb (DND)

Windows **tidak punya API publik resmi** untuk menyalakan Focus Assist / DND di
Windows 10. Windows 11 punya `Windows.UI.Shell.FocusSessionManager` untuk membaca
`IsFocusActive`, tetapi `TryStartFocusSession` dan `DeactivateFocus` adalah
**Limited Access Feature**. Keduanya butuh persetujuan dan unlock token dari
Microsoft. Tanpa token, otomatisasi DND belum bisa diandalkan.

Karena itu DND adalah strategi di balik satu trait, bukan panggilan langsung:

```rust
pub trait DndController {
    fn capability(&self) -> DndCapability;
    fn enable(&mut self) -> Result<(), DndError>;
    fn restore(&mut self) -> Result<(), DndError>;
}
```

`DndSession` mencatat apakah aplikasi yang mengubah DND. Kalau `enable` gagal,
banner manual tetap muncul. Kalau `restore` gagal, percobaan berikutnya mengulang.

Urutan strategi:

1. **A. Pengingat manual (default).** Selalu tersedia dan selalu jadi fallback.
   Banner muncul hanya saat timer fokus berjalan. Pusat notifikasi dibuka dengan
   Win + N di Windows 11 atau Win + A di Windows 10. Tombol "Buka pengaturan"
   membuka `ms-settings:quiethours`. Nggak ada efek samping dan nggak ada
   registry yang ditulis.
2. **B. `QuietHoursSettings` COM (eksperimental, opt-in).** Kandidat otomatis
   yang tidak butuh izin Microsoft dan bisa jalan di Windows 10 maupun 11. Pakai
   `CLSID_QuietHoursSettings`
   (`f53321fa-34f8-4b7f-b9a3-361877cb94cf`) dan
   `IQuietHoursSettings::UserSelectedProfile`, lalu set
   `Microsoft.QuietHoursProfile.PriorityOnly` atau
   `Microsoft.QuietHoursProfile.Unrestricted`. Per-user, tanpa admin. Proyek lain
   melaporkan ini jalan di Windows 10 dan 11, tetapi API-nya tidak resmi dan bisa
   berubah. Default mati. Baru aktif setelah lolos uji Windows.
3. **C. `FocusSessionManager` + token LAF (masa depan).** Jalur resmi ke
   Settings > System > Focus di Windows 11 22H2+. Baca `IsFocusActive` boleh
   tanpa izin. Untuk `TryStartFocusSession`, `DeactivateFocus`, dan
   `FocusSession.End`, Pungkas harus punya feature ID, token, dan attestation
   dari Microsoft. Belum diimplementasikan karena token belum ada.
4. **D. WNF (jangan dipakai dulu).** `WNF_SHEL_QUIET_MOMENT_SHELL_MODE_CHANGED`
   hanya memicu aturan otomatis "saat aplikasi fullscreen", bukan DND langsung.
   Hasilnya bergantung pada setting pengguna dan mudah patah. Simpan sebagai
   catatan riset, bukan implementasi.

**Game dan Settings > System > Focus.** Windows tidak punya API publik untuk
mengaku sebagai game. Aturan "When playing a game" memakai daftar Xbox Game Bar
(`HKCU\System\GameConfigStore\Children`) dan heuristik fullscreen/Direct3D
(`SHQueryUserNotificationState`). Menulis daftar itu atau memalsukan fullscreen
bukan jalur yang stabil. Jalur resmi ke Focus adalah
`Windows.UI.Shell.FocusSessionManager`: `IsFocusActive` boleh dibaca, tetapi
`TryStartFocusSession` dan `DeactivateFocus` adalah Limited Access Feature yang
butuh token Microsoft. Detail dan tabel opsi ada di
[`WINDOWS_FOCUS.md`](WINDOWS_FOCUS.md).

Yang **ditolak**:

- Mengaku sebagai game lewat `GameConfigStore`, Game Bar, atau fullscreen palsu.
  Tidak ada API resmi, rapuh setelah update Windows, dan bisa mengacaukan Auto HDR
  atau Game Bar pengguna.
- Memakai `FocusSessionManager.TryStartFocusSession` tanpa token LAF. Panggilan
  bisa gagal atau tidak stabil, jadi tidak boleh dijadikan default.

- Registry toast (`NOC_GLOBAL_SETTING_TOASTS_ENABLED`, `ToastEnabled`). Ini cuma
  mematikan toast, bukan DND. Butuh restart layanan/Explorer dan bisa menyembunyikan
  notifikasi penting.
- Registry `CloudStore` Windows 11. Nilainya blob biner dan butuh restart
  `WpnUserService`. Terlalu rapuh. `taskbar-focus` membuktikan jalur ini bisa
  menyalakan DND, tetapi path-nya berganti antar versi dan indikator di shell
  tidak ikut berubah.
- `SendInput` untuk menekan Win+N. Merebut fokus, bergantung layout, dan mudah
  patah setelah update Windows.
- `PresentationSettings.exe`. Itu mode presentasi, bukan DND.

Aturan keselamatan:

- Baca dan simpan profil asli sebelum mengubah. Tulis `dnd_modified_by_app = true`
  dan profil asli ke state.
- Set `PriorityOnly`, lalu baca ulang untuk memastikan perubahan benar-benar terjadi.
  Jangan anggap sukses hanya karena panggilan COM mengembalikan `S_OK`.
- Saat memulihkan, baca profil sekarang. Pulihkan hanya kalau masih
  `PriorityOnly`. Kalau pengguna sudah mengubahnya sendiri, jangan ditimpa.
- Pulihkan saat timer selesai, jeda, ✓, keluar dari tray, `Drop`, dan panic hook.
- Saat start, jika flag masih `true` (crash sebelumnya), pulihkan dulu.
- Saat timer selesai: pulihkan DND **sebelum** mengirim toast "Fokus selesai".
- Kalau pengguna sudah DND sebelum sesi, kembalikan ke kondisi asli; jangan
  mematikan DND mereka.
- Pengaturan "Aktifkan DND otomatis saat fokus" default **mati**.

Strategi A sudah diimplementasikan: banner hanya muncul saat timer fokus
berjalan, dan tombolnya membuka Settings. Strategi B belum.

Verifikasi nyata belum dilakukan karena pengembangan berjalan di Termux. Hasil
uji Windows 10 22H2 dan Windows 11 22H2/23H2/24H2 harus dicatat di sini sebelum
strategi B diaktifkan.

## Mock dan verifikasi visual

GUI Windows tidak bisa dijalankan di Termux. Karena itu:

- `docs/mock/index.html` adalah mock HTML mandiri untuk melihat tata letak,
  warna, timer, riwayat, undo, dan overlay dalam dua bahasa. Body memakai
  tumpukan font UI yang mudah dibaca (`Segoe UI Variable Text`, `Segoe UI`,
  `Noto Sans`, `Atkinson Hyperlegible`), bukan font tulis tangan.
- Mock bukan sumber kebenaran. Tes UI Rust tetap memakai `egui_kittest`.
- Verifikasi akhir: `windows-latest` di CI untuk kompilasi, lalu checklist manual
  di Windows 10 dan 11 (lihat `docs/TESTING.md`).

## Build lokal di Termux

`/storage/emulated/0` di-mount `noexec`, jadi build script Cargo gagal dengan
`Permission denied (os error 13)`. Semua build lokal memakai target dir di home:

```sh
CARGO_TARGET_DIR=$HOME/.cache/pungkas-target cargo test --workspace
```

Ini hanya alat pengembangan lokal; pengguna Windows memakai `cargo` biasa.

## Lain-lain

- Tidak ada telemetri, iklan, atau jaringan. Tidak ada pemeriksaan versi.
- Single instance lewat named mutex Win32, bukan file lock.
- Penulisan JSON atomik: file sementara + rename. File rusak di-rename ke
  `.bak`, aplikasi mulai kosong, dan kejadiannya dicatat di log.
- Nama Pungkas dipilih karena berarti "selesai" dan akronimnya pas dalam dua
  bahasa.
