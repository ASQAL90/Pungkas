# Testing

## Perintah

Semua perintah dijalankan dari root repo.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p pungkas-app --release
```

`cargo build -p pungkas-app` hanya menghasilkan aplikasi di Windows. Di Linux,
crate itu menjadi stub yang mencetak pesan.

### Di Termux

`/storage/emulated/0` tidak bisa mengeksekusi build script. Arahkan target ke
home:

```sh
CARGO_TARGET_DIR=$HOME/.cache/pungkas-target cargo test --workspace
CARGO_TARGET_DIR=$HOME/.cache/pungkas-target cargo clippy --workspace --all-targets -- -D warnings
```

## Yang sudah ditest otomatis

| Area | Tes |
|------|-----|
| Timer | mulai, jeda, lanjut, reset, selesai sekali, lompatan sleep, hitung waktu fokus |
| Papan | 8 slot, kategori dari posisi, batas 60 karakter, durasi valid, satu timer, deteksi pindah timer, swap, selesai + kosongkan slot |
| Riwayat | batas 5000, urutan terbaru dulu, panel dan toast undo, undo menghapus entri terbaru dan mengembalikan tugas, jendela 5 detik |
| Selesai & istirahat | popup setelah timer habis, konfirmasi dua langkah, istirahat 10 menit, tawaran 20/30 menit setelah dua sesi gagal, reset per hari/judul, lanjut tugas, batal saat mulai tugas lain |
| Pindah timer | minta konfirmasi, timer lama tetap jalan sampai dikonfirmasi, batal tidak mengubah apa pun, timer habis membatalkan permintaan |
| Pengaturan | default, clamp opasitas 60–100, round-trip JSON |
| DND | manual tidak mengubah setting; fake controller enable/restore sekali; gagal enable jatuh ke manual; gagal restore bisa diulang |
| i18n | toggle ID/EN, akronim PUNGKAS lengkap di dua bahasa |
| Render | `egui_kittest` memastikan merek, Q1–Q4, banner DND, tombol pengaturan, popup selesai, peringatan pindah timer, tombol konfirmasi kedua, tawaran istirahat, panel riwayat, dan toast undo tergambar |

## Gate per milestone

Setiap milestone harus lolos, berurutan:

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. Build Windows di CI (`windows-latest`)
5. Checklist manual di Windows 10 dan 11 untuk milestone yang menyentuh jendela

Jangan lanjut milestone kalau salah satu gagal.

## Checklist manual Windows

Belum dijalankan. Centang setelah aplikasi nyata bisa dibuka.

### Papan dan timer

- [ ] 8 baris, 4 kotak, warna dan label sesuai.
- [ ] Judul >60 karakter terpotong, bukan error.
- [ ] Durasi hanya 30–120 kelipatan 15; select terkunci saat Running.
- [ ] Hanya satu timer berjalan; mulai slot lain memunculkan peringatan.
- [ ] Peringatan pindah menampilkan judul tugas lama dan tugas baru.
- [ ] "Tetap di sini" menutup peringatan; timer lama tetap jalan tanpa jeda.
- [ ] "Pindah" memulai timer baru dan timer lama berhenti.
- [ ] Peringatan terbuka saat timer lama habis: peringatan hilang, popup selesai
      yang muncul.
- [ ] Sleep 10 menit saat timer jalan; setelah bangun sisa waktu benar.
- [ ] Timer selesai: bunyi, baris "Selesai" merah, tidak auto-hapus.
- [ ] Timer habis membuka popup "Tugas ... sudah selesai?".
- [ ] Tekanan pertama pada "Sudah selesai" hanya mengubah warna tombol dan
      menampilkan petunjuk; tugas masih ada.
- [ ] Tekanan kedua mengakhiri tugas, mencatat riwayat, lalu mengosongkan slot.
- [ ] "Nanti" menutup popup; ✓ pada baris yang sudah habis membuka popup lagi.
- [ ] "Belum selesai" menawarkan istirahat 10 menit.
- [ ] Istirahat tampil sebagai banner, hitung mundur benar, dan "Lewati" menutupnya.
- [ ] Setelah istirahat, "Lanjut tugas" memulai tugas yang sama dari durasi penuh.
- [ ] Memulai tugas lain saat istirahat membatalkan istirahat.
- [ ] Dua timer habis untuk tugas yang sama di hari yang sama menawarkan 20 atau
      30 menit; ganti hari atau ganti judul mengembalikan tawaran 10 menit.
- [ ] ✓ mengosongkan slot; toast undo 5 detik; undo mengembalikan tugas dan
      menghapus entri riwayat terbaru.
- [ ] Riwayat menyimpan waktu lokal dan bertahan setelah restart.

### Jendela

- [ ] Widget di bawah jendela lain, tidak pernah topmost.
- [ ] Klik widget, lalu klik aplikasi lain: widget turun lagi.
- [ ] Tidak muncul di taskbar dan Alt+Tab (default).
- [ ] Win+D: widget tetap terlihat (best effort).
- [ ] Pindah monitor, cabut monitor, ubah DPI 100/125/150%: posisi dan skala wajar.
- [ ] Restart: posisi, ukuran, dan isi papan kembali.
- [ ] Klik dua kali aplikasi: hanya satu instance.
- [ ] Tray: sembunyikan, tampilkan, keluar; repaint berhenti saat disembunyikan.
- [ ] Hotkey `Ctrl+Alt+F`; saat bentrok muncul peringatan, tidak crash.

### DND

- [ ] Default manual. Banner muncul hanya saat timer fokus berjalan.
- [ ] Banner hilang saat jeda, selesai, timer habis, dan istirahat.
- [ ] "Buka pengaturan" membuka halaman Focus Assist / DND di Settings.
- [ ] Windows 11: halaman yang terbuka adalah **System > Focus** (atau Focus
      assist di build lama).
- [ ] Aturan "When using an app in full-screen mode" memicu DND untuk aplikasi
      fullscreen. Pungkas sebagai widget 420x640 tidak memicunya; ini memang
      batas Windows, bukan bug.
- [ ] Pungkas tidak muncul sebagai game dan tidak menulis
      `HKCU\System\GameConfigStore`. Aturan "When playing a game" tidak
      diharapkan aktif hanya karena Pungkas berjalan.
- [ ] (Masa depan) `FocusSessionManager.IsFocusActive` terbaca benar tanpa LAF.
- [ ] (Masa depan C, butuh token LAF) `TryStartFocusSession` dan
      `DeactivateFocus` sinkron dengan timer Pungkas.
- [ ] Tidak ada registry atau `CloudStore` yang ditulis.
- [ ] Windows 10: Win + A membuka Action Center. Windows 11: Win + N membuka
      Notification Center.
- [ ] (Eksperimental B) COM `QuietHoursSettings` diuji di Windows 10 22H2 dan
      Windows 11 22H2/23H2/24H2: efek langsung, tanpa restart.
- [ ] (Eksperimental B) Profil asli dipulihkan setelah selesai, jeda, ✓, keluar,
      dan crash.
- [ ] (Eksperimental B) Timer selesai saat DND aktif: toast "Fokus selesai" tetap
      muncul.
- [ ] (Eksperimental B) Pengguna yang sudah DND sebelum sesi tidak kehilangan
      DND-nya.

### Ketahanan

- [ ] `state.json` rusak: di-rename ke `.bak`, aplikasi mulai kosong, tidak crash.
- [ ] Disk penuh atau file read-only: muncul pesan, tidak crash.
- [ ] Timer jalan 24 jam: tidak ada kebocoran memori.
- [ ] Tanpa jaringan: semua fitur tetap jalan.
