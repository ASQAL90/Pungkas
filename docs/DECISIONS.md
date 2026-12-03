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
- **`tray-icon 0.27.0`** dipakai untuk ikon tray dan menunya. `muda 0.22.0`
  masuk sebagai dependensi transitif. Hotkey global dan notifikasi belum
  ditambahkan; `global-hotkey 0.10.0` masih kandidat.
- **Dua arsitektur Windows: x64 dan x86 (i686).** Build x86 memakai
  `i686-pc-windows-msvc` dan berjalan di Windows 10 32-bit maupun 64-bit;
  build x64 memakai `x86_64-pc-windows-msvc`. Tidak ada build ARM64 native.
  COM `QuietHoursSettings` memakai pointer selebar target lewat crate `windows`,
  dan `build.rs` memilih `i686-w64-mingw32-windres` atau
  `x86_64-w64-mingw32-windres` sesuai `CARGO_CFG_TARGET_ARCH`.
- **Build silang x86 di Termux** memakai LLVM mingw i686, `-Z build-std`, dan
  symlink `libgcc.a`/`libgcc_eh.a` seperti build x64. Ini hanya untuk verifikasi
  lokal; artefak rilis tetap dibangun dengan MSVC di CI.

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
- **Undo tidak menimpa tugas baru.** Kalau slot asal sudah diisi lagi dalam
  jendela 5 detik, tugas yang dibatalkan kembali ke slot kosong pertama. Kalau
  papan penuh, undo ditolak dan entri riwayat tetap ada.
- **Judul wajib diisi.** Slot kosong atau berisi spasi saja tidak bisa memulai
  timer dan tidak bisa diselesaikan. Aturan ini ada di `Board::has_title`, jadi
  UI dan inti memakai satu definisi yang sama. Tombol ▶ dan ✓ tampil redup, dan
  percobaan start pada slot kosong tidak menjeda timer yang sedang berjalan.

## Alur selesai dan istirahat

Permintaan pengguna menambah alur setelah timer habis. PRD belum mengaturnya.

- **Timer habis tidak menghapus tugas.** Timer berhenti di nol, baris tetap
  "Selesai", lalu popup bertanya apakah tugas itu sudah selesai.
- **Selesai butuh dua tekanan.** Tekanan pertama hanya mengubah tombol menjadi
  warna aksen dan menampilkan petunjuk. Tekanan kedua mengakhiri tugas, mencatat
  riwayat, dan mengosongkan slot. Tugas tidak hilang di antara dua tekanan.
- **✓ pada timer yang sudah habis membuka popup yang sama**, bukan langsung
  menghapus. ✓ pada tugas idle/berjalan juga tidak langsung menghapus: dialog
  konfirmasi singkat muncul dulu. Kalau timer sedang berjalan, timer dijeda
  selama dialog terbuka dan lanjut lagi bila pengguna membatalkan.
- **Papan disimpan saat berubah dan saat keluar.** `board.json` memuat delapan
  slot, durasi, dan status timer. Saat dibuka, data dinormalisasi: judul
  dipotong ke 60 karakter, durasi dijepit ke 30–120 menit, timer ganda
  dipangkas ke satu slot aktif, dan timer berjalan tetap dihitung dengan jam
  dinding. Tugas yang sudah diisi tidak hilang setelah aplikasi ditutup.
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

## Jendela, header, dan tray

- Jendela utama memakai `decorations(false)` dan `resizable(false)`. Tidak ada
  title bar bawaan; ikon, nama, titik seret, dan tombol ada di header.
  `ViewportCommand::StartDrag` dipanggil saat header atau titik seret di-drag.
- **Label tidak bisa dipilih.** `interaction.selectable_labels = false` dipasang
  global saat aplikasi dibuat, jadi menyeret jendela atau baris tidak pernah
  memulai seleksi teks, termasuk di overlay modal. `TextEdit` tetap punya
  seleksi sendiri.
- **Kursor mengikuti aksi:** `Grab`/`Grabbing` di titik seret jendela dan baris,
  `Text` di kolom judul, `PointingHand` di timer, prioritas, selesai, dan chip,
  serta `NotAllowed` di tombol yang redup. Semua digambar lewat helper
  `crates/ui/src/cursor.rs` supaya konsisten.
- **Seret baris hanya dari titik kiri.** Titik itu satu-satunya drag source;
  baris lain menjadi drop target dan menampilkan garis aksen di atas atau
  bawahnya. Saat dilepas, `Board::move_to` menggeser slot dan mengikuti timer
  yang sedang aktif. Panah ▲ ▼ tetap ada sebagai jalur alternatif.
- Header memuat pita monokrom 22 px dari `icon-mono-128.rgba`, diwarnai dengan
  tinta tema (`theme::ink`). Ikon jendela native tetap memakai tile penuh warna;
  hanya chrome di dalam form yang monokrom. Tombol ×, bantuan, latar, tema,
  riwayat, dan pengaturan digambar sebagai shape, bukan glyph font, sehingga
  warnanya ikut terang/gelap dan tetap tajam di DPI pecahan.
- Kolom papan punya header tetap: Tugas, Timer, Prio, Status. Baris dipadatkan
  (dropdown durasi, jam, tombol ▶/❚❚, panah prioritas, tombol ✓ bulat) dan
  `ScrollArea` tetap ada sebagai jaring pengaman, tetapi pada 420×640 kedelapan
  baris dan header kolom muat tanpa menggulir. `BOARD_CHROME` diukur 184 px dan
  tinggi baris minimum 38 px; tes `eight_rows_fit_the_default_window_without_scrolling`
  mengunci batas bawah baris ke-8. Saat banner DND atau istirahat tampil, banner
  itu menggantikan subjudul dan tetap satu baris, sehingga tes
  `eight_rows_fit_with_the_dnd_banner` dan `eight_rows_fit_with_the_break_banner`
  memastikan baris ke-8 tidak terdorong keluar jendela. Ikon tombol digambar
  sebagai shape, bukan glyph, karena font bawaan tidak punya ✓ atau ❚❚. Label
  aksesibilitas dan tooltip tetap `Mulai`/`Jeda`, `Selesai`/`Finish`, dan
  `Naik`/`Turun`, bukan `OK`.
- Label kategori ditulis horizontal di atas tiap kotak, bukan teks vertikal di
  kiri, supaya tidak perlu memiringkan kepala saat membaca. Pita aksen tipis
  tetap membawa warna kategori.
- Tombol × menyembunyikan jendela lewat `ViewportCommand::Visible(false)` bila
  tray tersedia dan `close_to_tray` menyala. Jendela tersembunyi tidak punya
  entri taskbar. Klik kiri tray atau menu "Buka Pungkas" memanggil
  `Visible(true)`, `Minimized(false)`, dan `Focus`.
- Permintaan tutup native (Alt+F4/taskbar) mengikuti aturan yang sama:
  `CancelClose` + sembunyikan, atau keluar. Tray "Keluar" menandai `quitting`
  supaya tidak dicegat.
- Kalau tray gagal dibuat, × dan tutup native langsung keluar. Tidak ada state
  tersembunyi tanpa jalan kembali.
- **Tray memakai event handler, bukan polling.** `TrayIconEvent` dan `MenuEvent`
  memasang handler saat aplikasi mulai. Handler hanya menyalakan flag atomik
  lalu memanggil `request_repaint`, jadi jendela yang tersembunyi dan idle
  benar-benar tidur; tidak ada timer 250 ms yang membangunkan UI terus-menerus.
- Menu tray bilingual: "Buka Pungkas / Open Pungkas" dan "Keluar / Quit".
  Klik kiri membuka jendela; klik kanan membuka menu.
- Z-order "di bawah jendela lain" dari rencana awal tidak dipakai. Jendela ini
  jendela biasa yang bisa difokuskan; yang penting tidak topmost.
- **Jalankan saat Windows menyala** ada di Pengaturan dan default **menyala**.
  Pungkas menulis satu nilai `Pungkas` di
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` berisi path exe yang
  dikutip, jadi path berspasi tetap utuh dan tidak perlu hak administrator.
  Nilai ditulis ulang tiap peluncuran supaya exe yang dipindah tetap benar;
  mematikan opsi menghapus nilai itu saja, bukan nilai milik program lain.
  Kalau registry menolak, pilihan tidak disimpan, checkbox kembali, dan catatan
  singkat muncul di Pengaturan. Ini satu-satunya registry yang ditulis; jalur
  DND tidak menulis registry.

## Pembaruan

- **Sumber:** GitHub Releases publik untuk `ASQAL90/Pungkas`, lewat
  `GET /repos/ASQAL90/Pungkas/releases/latest`. Repo privat tidak bisa dibaca
  tanpa token, jadi rilis harus publik. Tidak ada token yang disimpan.
- **Pemeriksaan otomatis aktif secara default**, sekali saat mulai lalu setiap
  24 jam selama aplikasi berjalan. Bisa dimatikan lewat centang di Pengaturan.
  Hasil otomatis hanya menandai ikon Pengaturan dengan titik; popup rilis tidak
  menginterupsi sesi fokus. Membuka Pengaturan atau menekan **Periksa
  pembaruan** membuka popup berisi catatan rilis dan pilihan **Perbarui
  sekarang**, **Nanti**, atau **Abaikan versi ini**. Versi yang diabaikan hanya
  dilewati sampai versi lebih baru muncul; pemeriksaan manual tetap
  menampilkannya agar pilihan bisa diubah.
- **Versi selalu terlihat** di bagian Pembaruan: `Versi saat ini 0.1.0`, atau
  `0.1.0 » 0.2.0` saat ada rilis baru. Panah `→` tidak dipakai karena font
  bawaan egui tidak memilikinya; `»` dirender dengan benar di kedua tema.
- **Aset dipilih dari versi dan arsitektur proses.** Nama ZIP harus persis
  `Pungkas-<versi-rilis>-windows-x64.zip` atau `-windows-x86.zip`. ZIP dengan
  sufiks arsitektur yang benar tetapi versi lain ditolak, sehingga rilis yang
  salah menaruh aset lama tidak bisa memasang build yang tidak cocok.
- **Bertahan terhadap rilis yang rusak atau berbahaya.** Respons API dibatasi
  4 MiB, daftar checksum 1 MiB, ZIP 128 MiB, `pungkas.exe` 64 MiB, metadata
  `pending.json` 64 KiB, catatan rilis 16.000 karakter, dan aset maksimal 64.
  Ukuran ZIP yang diunduh harus sama dengan ukuran aset rilis bila dilaporkan,
  dan salinan isi ZIP juga dibatasi walaupun header ZIP berbohong. ZIP dengan
  lebih dari 10.000 entri ditolak.
- **Jaringan hanya ke host GitHub.** URL wajib HTTPS, tanpa userinfo, port,
  spasi, atau karakter kontrol. Host yang diterima hanya `api.github.com`,
  `github.com`, `objects.githubusercontent.com`, `githubusercontent.com`, dan
  subdomain `*.githubusercontent.com`. Redirect tidak diikuti otomatis oleh
  WinHTTP; updater membaca `Location`, memvalidasi ulang host, lalu mengikuti
  paling banyak lima redirect. TLS dibatasi ke 1.2/1.3 dan fallback protokol
  lama dimatikan.
- **Verifikasi wajib.** Updater memakai digest `sha256:` dari GitHub bila ada;
  kalau tidak, ia mengambil aset rilis `SHA256SUMS.txt`. Tanpa salah satu
  sumber, unduhan ditolak. ZIP hanya dibaca untuk satu entri `pungkas.exe`,
  bukan diekstrak seluruhnya.
- **Staging** di `%APPDATA%\Pungkas\update\<arch>\` (`download.zip`,
  `pungkas.exe`, `pending.json`), terpisah per arsitektur supaya build x86
  tidak pernah memasang exe x64. Setelah unduhan terverifikasi, tombol
  **Mulai ulang** menjalankan exe yang sama dengan `--apply-update <pid>`.
  Helper ini berjalan sebelum single-instance dan tanpa jendela; ia menunggu
  proses lama keluar, mengganti exe, lalu membuka build baru. Exe lama
  disimpan sementara sebagai `pungkas-old-<pid>.exe` dan dihapus bila bisa.
- **Jaringan hanya WinHTTP** (`winhttp.dll`) sehingga tidak ada TLS stack yang
  ikut dibundel. ZIP membaca deflate lewat crate `zip`; checksum lewat `sha2`.
  Ini menambah dua dependensi langsung.
- **Kegagalan tidak mematikan aplikasi.** Unduhan gagal atau checksum salah
  hanya menampilkan catatan singkat di Pengaturan. Kalau helper gagal setelah
  proses lama keluar, ia menghapus staging yang gagal, menulis `last-error.txt`,
  dan mencoba membuka exe lama. Build lama yang terbuka membaca alasan itu sekali
  dan menampilkannya di bagian Pembaruan, jadi tombol **Mulai ulang** tidak
  menutupi kegagalan berulang. Kalau build baru gagal dijalankan, helper
  mengembalikan `pungkas.exe` lama sebelum melaporkan error. PID induk `0`
  ditolak, staging dibersihkan, dan helper langsung membuka exe yang ada.
- **Batas autentikasi.** SHA-256 dari rilis yang sama mendeteksi unduhan
  korup atau transfer yang salah, tetapi bukan repo/akun GitHub yang
  dikompromikan: penyerang yang bisa mengganti ZIP juga bisa mengganti
  checksum. Autentikasi penerbit membutuhkan code signing dan verifikasi
  signature di updater; keduanya belum ada. Sampai itu tersedia, updater
  diperlakukan sebagai pembaruan dari repo tepercaya, bukan jalur distribusi
  yang tahan kompromi.
- **Rilis** dibuat oleh `.github/workflows/release.yml` saat tag `v*` di-push:
  dua ZIP portabel plus `SHA256SUMS.txt` di akar rilis. ZIP sengaja tidak
  di-commit. ZIP pengguna hanya berisi exe, README, LICENSE, dan
  THIRD_PARTY_NOTICES; folder `brand/` tetap ada di repo tetapi tidak ikut
  dikirim.
- **Riwayat** bisa disaring per tanggal lewat kalender, 10 entri per halaman,
  dan filter kembali ke semua tanggal setiap panel dibuka. **Salin** dan
  **Ekspor CSV** mengambil semua entri yang cocok dengan filter, bukan hanya
  halaman yang terlihat. Ekspor memakai dialog **Simpan sebagai** Windows
  lewat `GetSaveFileNameW`; error dialog dibaca lewat `CommDlgExtendedError`,
  bukan dianggap "dibatalkan". File ditulis ke `.tmp` di folder tujuan lalu
  diganti dengan `MoveFileExW` + `MOVEFILE_REPLACE_EXISTING`, jadi ekspor yang
  gagal tidak merusak CSV lama dan tidak meninggalkan file setengah jadi.
- **Undo** tampil sebagai bilah penuh di bawah dengan latar kontras tinggi,
  bilah kemajuan 3 px, judul berelipsis, dan tombol **Batalkan** selebar tetap.
  Selama undo aktif aplikasi meminta repaint tiap 16 ms, jadi bilah bergerak
  mulus alih-alih melompat sekali per detik; bilah juga naik halus 160 ms saat
  pertama muncul.
- **Salin membawa rencana dan fokus.** Satu baris per tugas berisi stempel
  waktu, judul, menit rencana, dan menit fokus, memakai label bahasa yang
  sedang aktif. CSV sudah punya kolom yang sama, jadi keduanya konsisten.
- **Kalender riwayat** memakai popup toggle dengan `CloseOnClickOutside`, bukan
  menu `CloseOnClick`, supaya panah bulan tidak menutup kalender. Header bulan
  dan tahun dipusatkan, hari bertitik menandai tanggal yang punya riwayat,
  Sabtu/Minggu memakai aksen, dan hari ini diberi outline. Tanggal terpilih
  mengisi sel dengan aksen. Panel tetap 10 entri per halaman.
- **Baris yang diseret punya bayangan.** Salinan baris digambar di layer
  tooltip dan mengikuti offset pegangan, baris asal meredup, dan garis drop
  tetap menjadi penanda tujuan. Ini membuat seret terasa memindahkan tugas,
  bukan menggambar garis di papan.
- **Tombol standar punya outline.** `theme::style_widgets` diterapkan ke style
  terang dan gelap: idle transparan dengan outline, hover memakai veil lembut
  dan outline lebih kuat, active lebih pekat. Aksi utama tetap terisi tinta.
  Tombol `frame(false)` di dialog diubah menjadi tombol outlined, dan tab
  Bantuan/Filosofi/Kredit menjadi tombol tersegmentasi.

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
- Gagal mengaktifkan belum tentu berarti tidak ada perubahan: tulis bisa
  diterima tetapi bacaan balik gagal. Rekaman profil asli tetap disimpan dan
  pemulihan tetap dicoba saat sesi berakhir atau saat aplikasi ditutup.
- Pulihkan saat timer selesai, jeda, ✓, keluar dari tray, dan `Drop` (termasuk
  unwinding normal). Setelah crash atau abort yang melewati `Drop`, rekaman
  recovery di disk dipulihkan saat aplikasi start lagi.
- Saat start, jika flag masih `true` (crash sebelumnya), pulihkan dulu.
- Saat timer selesai: pulihkan DND **sebelum** mengirim toast "Fokus selesai".
- Kalau pengguna sudah DND sebelum sesi, kembalikan ke kondisi asli; jangan
  mematikan DND mereka.
- Pengaturan "Aktifkan DND otomatis saat fokus" default **menyala** setelah uji
  pengguna menunjukkan jalur COM bekerja. Pilihan tersimpan tetap menang, dan
  centang **Otomatis** bisa dimatikan kapan saja.

`DndSession::is_active` membaca profil Windows kembali, bukan hanya mengingat
balasan COM. Saat fokus berjalan, status diperiksa ulang tiap 30 detik; panggilan
COM tidak resmi ini bisa memblokir, jadi intervalnya sengaja jauh dari laju
frame. Kalau DND mati di tengah sesi, banner menampilkan catatan singkat "DND
belum aktif." beserta tombol **Buka pengaturan**. Catatan itu satu baris,
menggantikan subjudul, dan tidak mendorong papan keluar jendela. Log diagnostik
`%APPDATA%\Pungkas\dnd.log` dirotasi pada 256 KiB dan setiap baris dipotong
1.000 karakter.

Strategi A tetap tersedia: kalau **Otomatis** dimatikan, banner hanya
mengingatkan dan tombolnya membuka Settings. Strategi B tetap memakai COM
`QuietHoursSettings` yang tidak resmi, jadi kegagalan selalu jatuh ke pengingat
manual, bukan ke state setengah aktif.

Verifikasi nyata belum dilakukan karena pengembangan berjalan di Termux. Hasil
uji Windows 10 22H2 dan Windows 11 22H2/23H2/24H2 harus dicatat di sini sebelum
strategi B diaktifkan.

## Tema, latar, dan bantuan

- **Tema**: terang, gelap, dan sistem. Default mengikuti sistem sampai pengguna
  menekan tombol tema pertama kali. Pilihan disimpan di `settings.json`.
- **Dua latar**: Meja Kertas (hangat, titik halus) dan Lengkung Fokus (lengkung
  navy dengan bloom amber). Keduanya punya versi terang dan gelap. Satu tombol
  berganti latar dan menampilkan pratinjau latar tujuan: kisi titik untuk Meja
  Kertas, lengkung untuk Lengkung Fokus. Pilihan ikut tersimpan.
- **Satu tombol tema**, bukan dua. Ikon digambar dengan shape, bukan glyph
  Unicode, karena font bawaan egui tidak punya karakter matahari/bulan dan akan
  tampil sebagai tofu di Windows. Tombol menampilkan mode tujuan.
- **Warna kotak lebih pekat** supaya empat prioritas terbaca dari jauh. Baris
  memakai veil terang di atas warna kotak, label kategori punya pita aksen, dan
  baris yang timernya jalan diberi garis aksen. Saat pointer melewati baris,
  veil-nya naik satu tingkat seperti di mock.
- **Ikon latar adalah miniatur monokrom dari latar sebenarnya.** Meja Kertas
  memakai bloom sudut, garis sambung horizontal, dan kisi titik; Lengkung Fokus
  memakai dua lengkung konsentris tanpa titik pusat. Siluet tekstur dibuat lebih
  pekat di tema gelap, bukan sekadar versi terang yang diredupkan. Titik latar
  berjarak 34 px adalah tekstur kertas, bukan penanda data; satu-satunya titik
  yang punya arti ada di kalender riwayat.
- **Geometri lengkung mengikuti mock.** Pusat lingkaran di 116% lebar dan -16%
  tinggi, radius sampai sudut terjauh, pita utama 53.5–63%, dan garis tipis
  70–70.7%. Posisi lama menaruh pita di belakang papan; posisi ini membuatnya
  melintasi title bar, margin, dan celah kotak. Alpha arc, bloom, seam, dan
  kisi titik dinaikkan khusus untuk tema gelap.
- **Mock dipakai penuh untuk tampilan.** Padding 10 px, title bar 40 px dengan
  tiga titik seret, header kolom huruf kapital, chip 24 px, jarak kotak 7 px,
  dan padding kotak 5 px mengikuti `docs/mock/index.html`. Delapan baris berbagi
  sisa tinggi jendela seperti `1fr` di mock, jadi tidak ada ruang kosong di
  bawah papan pada 420×640. Rotasi kotak ±0.25° tidak ditiru karena membuat
  teks kurang tajam di DPI pecahan; warna, ukuran, dan susunannya tetap sama.
- **Bantuan / Filosofi / Kredit adalah modal di dalam jendela utama**, bukan
  jendela kedua. Tiga tab, bisa digulir, dan bisa ditutup dengan tombol × atau
  Escape. Tidak ada permintaan jaringan; tautan repositori hanya hyperlink.
- **Arti nama**: `pungkas` berasal dari bahasa Jawa. KBBI mencatat `memungkasi`
  = mengakhiri/menyelesaikan dan `pungkasan` = akhir/terakhir. Akronim
  P-U-N-G-K-A-S adalah jembatan keledai untuk cara kerja, bukan arti harfiah.
  Sumber yang disebut di UI: KBBI VI Daring dan KBJI.

## Ikon

- **Arah yang dipilih: Satu Tarikan.** Satu pita menerus: centang di bawah,
  lengan panjangnya melengkung menjadi cincin timer yang terbuka tepat di
  arah titik centang. Empat warna mengalir di sepanjang pita: koral, amber,
  periwinkle, azure.
- Urutan koral → amber → periwinkle → azure dipilih karena amber yang langsung
  menuju azure melewati hijau dan terlihat keruh. Lewat periwinkle, transisi
  hangat ke dingin tetap bersih tanpa pita zaitun.
- Tiga arah lain (Cincin Pungkas, Lembar Lipat, Monogram P) tetap tersimpan di
  `tools/icon_mocks.py` sebagai bahan perbandingan, bukan bagian dari paket.
- Geometri ditulis tangan di `tools/build_brand.py` sebagai angka. Tidak ada
  autotrace dan tidak ada raster sumber; SVG adalah master, semua PNG/ICO/ICNS
  diturunkan darinya.
- Stroke 84 px, skala 0,92 tentang pusat optik (512, 500). Di bawah 24 px lubang
  cincin menutup menjadi kepala padat, tetapi centang dan lengkungnya masih
  terbaca. Tidak ada versi kecil yang digambar ulang, jadi bentuk tidak bergeser
  antar ukuran.
- Tile tetap navy di kedua tema. Varian terang dan gelap hanya berbeda pada
  kedalaman gradasi tile dan satu tingkat kecerahan pita.
- **Chrome memakai versi monokrom.** Pita `pungkas-icon-mono.svg` dirender ke
  `icon-mono-128.rgba`, lalu diwarnai tinta tema. Tombol toolbar digambar
  sebagai garis dan bidang monokrom; saat hover, latar chip menjadi tinta dan
  ikonnya berbalik ke warna latar. Tidak ada ikon berwarna di dalam form.

## Mock dan verifikasi visual

GUI Windows tidak bisa dijalankan di Termux. Karena itu:

- `docs/mock/index.html` adalah acuan visual untuk tata letak, warna, timer,
  riwayat, undo, dan overlay dalam dua bahasa. Body memakai tumpukan font UI
  yang mudah dibaca (`Segoe UI Variable Text`, `Segoe UI`, `Noto Sans`,
  `Atkinson Hyperlegible`), bukan font tulis tangan.
- Perilaku dan aksesibilitas tetap ditentukan oleh tes Rust `egui_kittest`;
  mock hanya mengatur tampilan. Bila keduanya berbeda, tes yang menang.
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

- Tidak ada telemetri atau iklan. Satu-satunya koneksi keluar adalah
  pemeriksaan pembaruan GitHub dan unduhan yang dipilih pengguna.
- Single instance lewat named auto-reset event `Local\Pungkas.Show`, bukan file
  lock. Instance pertama menunggu event di thread latar; peluncuran berikutnya
  memberi sinyal lalu keluar. Sinyal menyalakan `SHOW_REQUESTED` dan
  `request_repaint`, jadi jendela pertama kembali ke depan tanpa jendela kedua.
- **Penulisan JSON atomik dan tahan korupsi.** File sementara ditulis, di-`sync_all`,
  lalu di-rename. File state di atas 8 MiB (1 MiB untuk recovery) dan JSON yang
  tidak valid di-rename ke `<nama>.corrupt-<timestamp>`, bukan ditimpa; aplikasi
  mulai dari default dan mencatat alasannya di `storage.log` (rotasi 256 KiB).
  Penulisan yang gagal tidak menghapus data lama, dan `board.json`/`history.json`
  dicoba lagi setelah 5 detik. `history.json` dinormalisasi saat dimuat: judul
  dibersihkan, durasi dijepit, dan menit fokus tidak melebihi rencana.
- **Bagian Data di Pengaturan.** **Hapus riwayat** mengosongkan `history.json`
  tanpa menyentuh papan dan memakai konfirmasi dua tekanan; undo yang masih
  terbuka ikut dibuang supaya entri tidak kembali. **Bersihkan cache** hanya
  menghapus folder `update`, `storage.log*`, `dnd.log*`, dan sisa `.tmp`.
  `settings.json`, `board.json`, `history.json`, `dnd-recovery.json`, dan file
  `.corrupt-*` dipertahankan karena itu state pengguna, bukan cache. Tombol
  cache ditahan selama unduhan berjalan atau pembaruan sudah di-staging dan
  menunggu restart.
- **Satu widget tutup untuk header dan modal.** Tombol × di papan, Pengaturan,
  Riwayat, dan Bantuan memakai `widgets::close_chip` yang sama: kotak tetap
  24×24, garis 1.4 px, isi tinta saat hover, dan teks berlawanan warna. Ukuran
  tetap membuat modal terpusat tidak bergeser saat pointer menyentuh tombol.
- **Ghost seret rata kiri.** Label judul pada salinan baris memakai slot
  `left_to_right`, bukan `add_sized` yang memusatkan child, supaya posisinya
  sama dengan kolom tugas di baris asli.
- **Field pengaturan yang tidak dipakai dihapus.** `opacity_percent`,
  `sound_enabled`, `toast_enabled`, dan `hotkey` tidak lagi ada di `Settings`
  karena tidak ada UI atau perilaku yang memakainya. JSON lama yang masih
  memuat field itu tetap terbaca; field asing diabaikan.
- **Cache riwayat memakai revisi.** `History` menyimpan revisi in-memory yang
  naik setiap `push`, undo, atau normalisasi. Panel riwayat hanya menghitung
  ulang indeks filter dan penanda kalender saat revisi atau tanggal berubah,
  bukan setiap frame.
- Nama Pungkas diambil dari bahasa Jawa (`memungkasi` = mengakhiri,
  `pungkasan` = terakhir). Akronimnya kebetulan pas dalam dua bahasa; akronim
  itu mnemonic, bukan arti kata.
