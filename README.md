<p align="center"><img src="assets/icon/icon-256.png" alt="Ikon Pungkas" width="128"></p>

# Pungkas

[![Rilis terbaru](https://img.shields.io/github/v/release/asqal90/Pungkas?label=rilis%20terbaru)](https://github.com/ASQAL90/Pungkas/releases/latest)
[![Unduh](https://img.shields.io/badge/unduh-Windows%2010%2F11-0078D6?logo=windows&logoColor=white)](https://github.com/ASQAL90/Pungkas/releases/latest)
[![Lisensi](https://img.shields.io/badge/lisensi-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D6?logo=windows&logoColor=white)](https://github.com/ASQAL90/Pungkas/releases)

Papan fokus kecil untuk Windows. Delapan slot, empat kotak prioritas, satu
timer. Dibikin pakai Rust dan egui, tanpa WebView dan tanpa Electron. Jaringan
cuma dipakai untuk memeriksa pembaruan.

Build tersedia untuk Windows 64-bit (x64) dan 32-bit (x86).

## Unduh

Ambil ZIP di [halaman rilis](https://github.com/ASQAL90/Pungkas/releases/latest).
Pilih `windows-x64` kalau Windows kamu 64-bit, atau `windows-x86` kalau 32-bit.
Ekstrak ke folder sendiri, lalu jalankan `pungkas.exe`. Tidak ada installer.

Build ini belum ditandatangani. Saat pertama dibuka, SmartScreen mungkin
menampilkan peringatan; pilih **More info**, lalu **Run anyway**. Kalau mau
memastikan unduhan tidak rusak, cocokkan dengan `SHA256SUMS.txt` di rilis yang
sama.

## Kenapa

Papan tulis kecil di desktop. Isi tugas, pilih durasi, tekan ▶. Selesai satu,
tekan ✓. Pungkas berarti selesai.

Saya bikin ini karena papan tugas yang terlalu penuh malah bikin bingung mau
mulai dari mana. Delapan slot terasa cukup: sisanya masuk antrian kerja, bukan
jadi tumpukan notifikasi. Tidak ada akun, tidak ada sinkronisasi, dan tidak ada
data yang dikirim ke mana pun.

Kalau timer habis, Pungkas bertanya dulu: tugas ini sudah selesai? Tekan
"Sudah selesai" sekali untuk bersiap, lalu sekali lagi untuk mengakhiri. Kalau
belum, ambil istirahat 10 menit untuk mengumpulkan niat. Dua timer habis untuk
tugas yang sama di hari yang sama menawarkan istirahat 20 atau 30 menit.

Saat timer fokus berjalan, banner kecil mengurus DND. **Otomatis** aktif secara
default: Pungkas memakai COM `QuietHoursSettings` yang tidak resmi untuk
menyalakan DND selama timer fokus, membaca profil Windows kembali untuk
memastikan benar-benar aktif, lalu memulihkannya saat timer berhenti. Jalur DND
tidak menulis registry. Selama fokus, status dibaca ulang tiap 30 detik.

Kalau DND gagal atau dimatikan di tengah sesi, banner satu baris menampilkan
**DND belum aktif.** dengan tombol **Buka pengaturan**. Banner memakai tempat
subjudul, jadi kedelapan baris papan tetap terlihat tanpa menggulir. Centang
**Otomatis** bisa dimatikan kapan saja; Pungkas lalu hanya mengingatkan dan
tidak menyentuh pengaturan Windows. Detail dan risiko ada di
[`docs/WINDOWS_FOCUS.md`](docs/WINDOWS_FOCUS.md).

Judul tugas wajib diisi. Slot kosong atau berisi spasi saja tidak bisa memulai
timer dan tidak bisa menandai selesai; tombolnya tampil redup sampai ada tugas
yang jelas. Menekan ✓ pada tugas yang belum selesai selalu meminta konfirmasi
dulu. Kalau timer sedang jalan, timer dijeda selama dialog terbuka dan lanjut
lagi bila dibatalkan.

Tugas yang sudah diisi tetap ada setelah aplikasi ditutup. Papan disimpan di
`%APPDATA%\Pungkas\board.json` setiap kali berubah, dan timer tetap menghitung
dengan jam dinding, jadi sisa waktunya benar saat aplikasi dibuka lagi.

Pungkas hanya membuka satu jendela. Menjalankan `pungkas.exe` lagi tidak membuat
jendela baru; instance pertama dibawa ke depan. Batas delapan slot adalah
sengaja: fokus pada delapan pekerjaan yang sudah ditulis, dan simpan sisanya
sebagai antrian kerja, bukan jendela kedua.

Pengaturan punya opsi **Jalankan saat Windows menyala**, aktif secara default.
Saat opsi ini menyala, Pungkas menulis satu nilai `Pungkas` di
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` berisi path aplikasi;
tidak perlu hak administrator. Mematikan opsi menghapus nilai itu. Ini
satu-satunya registry yang ditulis Pungkas. Kalau Windows menolak perubahan,
catatan singkat muncul di Pengaturan dan pilihan tidak berubah.

Pembaruan diambil dari GitHub Releases. Pemeriksaan otomatis aktif secara
default: sekali saat aplikasi dibuka, lalu setiap 24 jam selama aplikasi
berjalan. Hasil otomatis hanya menandai ikon Pengaturan dengan titik kecil.
Membuka Pengaturan atau menekan **Periksa pembaruan** menampilkan dialog rilis
berisi ringkasan catatan rilis dan pilihan **Perbarui sekarang**, **Nanti**, atau
**Abaikan versi ini**. Versi yang diabaikan hanya dilewati sampai versi yang
lebih baru muncul lagi, dan pemeriksaan manual tetap menampilkannya.

Bagian Pembaruan selalu menampilkan **Versi saat ini 0.1.0**; kalau ada rilis
baru, tampil sebagai `0.1.0 » 0.2.0`. Unduhan diverifikasi dengan SHA-256 dari
GitHub, disimpan terpisah per arsitektur, lalu **Mulai ulang** memasangnya lewat
helper kecil yang menunggu proses lama keluar. Kalau pemasangan gagal, build
lama dipulihkan dan alasannya muncul di Pengaturan saat aplikasi dibuka lagi.
Tidak ada pemasangan diam-diam dan tidak ada data pengguna yang dikirim. Rilis
harus publik agar pemeriksaan tanpa login bisa berjalan.

Pengaturan juga punya bagian **Data**. **Hapus riwayat** mengosongkan catatan
tugas selesai tanpa mengubah papan; klik sekali lagi pada **Yakin hapus?** untuk
mengonfirmasi. **Bersihkan cache** menghapus log dan unduhan pembaruan
sementara, bukan pengaturan, papan, riwayat, atau catatan pemulihan DND. Tombol
cache ditahan selama pembaruan belum selesai supaya file pasangnya tidak
hilang.

Windows menentukan "sedang bermain game" lewat daftar Xbox Game Bar dan deteksi
fullscreen/Direct3D. Tidak ada API resmi untuk mengaku sebagai game, jadi
Pungkas tidak memalsukan status itu. Jalur resmi ke Settings > System > Focus
adalah `FocusSessionManager`, tetapi memulai sesi Focus butuh token Limited
Access dari Microsoft. Analisis lengkap ada di
[`docs/WINDOWS_FOCUS.md`](docs/WINDOWS_FOCUS.md).

Menekan ▶ di slot lain saat satu timer berjalan memunculkan peringatan. Timer
lama tetap jalan sampai perpindahan dikonfirmasi. Pindah timer dianggap
distraksi, jadi itu harus jadi pilihan sadar.

Tugas yang selesai dicatat di riwayat lokal, maksimal 5000 entri. Tombol jam di
kanan atas membuka daftar itu, terbaru di atas. Daftar bisa disaring lewat
kalender berdasarkan tanggal, ditampilkan 10 entri per halaman, dan filter
kembali ke **Semua tanggal** setiap kali panel dibuka. Kalender menandai hari
yang punya riwayat dengan titik, menyorot Sabtu dan Minggu, dan menandai hari
ini dengan garis aksen. **Salin** menyalin semua entri yang cocok dengan filter
sebagai teks satu baris per tugas, lengkap dengan menit rencana dan menit fokus;
**Ekspor CSV** menyimpannya lewat dialog **Simpan sebagai** bawaan Windows, juga
untuk semua halaman yang cocok.

Selama 5 detik setelah pencatatan, bilah lebar di bawah menawarkan **Batalkan**
dengan bilah kemajuan tipis yang bergerak mulus mengikuti waktu: entri terbaru
dihapus dan tugas kembali ke slotnya dengan durasi rencana. Judul panjang
dipotong dengan elipsis agar tombol **Batalkan** tidak pernah terdorong keluar,
dan bilahnya naik halus saat pertama muncul.

Jendela Pungkas tidak memakai title bar bawaan. Ikon monokrom, nama, dan titik
seret ada di header, dan jendela bisa dipindah dari area itu. Ikon header dan
tombol toolbar mengikuti warna tinta tema terang atau gelap, jadi tetap tenang
dan terbaca tanpa warna tambahan. Ukurannya tetap, tidak bisa di-resize. Tombol × menyembunyikan jendela ke tray supaya taskbar bersih; klik
kiri ikon tray atau menu **Buka Pungkas** mengembalikannya. Di Pengaturan, opsi
**Tutup jendela ke tray** bisa dimatikan, dan × langsung keluar. Kalau tray gagal
dibuat, × juga keluar supaya jendela tidak pernah hilang tanpa jalan kembali.

Prioritasnya sederhana:

| Kotak | Arti | Yang dikerjakan |
|-------|------|-----------------|
| Q1 | Penting + mendesak | Sekarang |
| Q2 | Penting, nggak mendesak | Dijadwalkan |
| Q3 | Nggak penting, mendesak | Didelegasikan |
| Q4 | Nggak penting, nggak mendesak | Dibuang atau ditunda |

Pindah baris dengan ▲ ▼, atau seret titik di kiri baris. Hanya titik itu yang
bisa memulai seret, jadi memilih teks atau menekan tombol tidak pernah
memindahkan tugas. Saat diseret, salinan baris ikut menempel di bawah kursor
sebagai bayangan, baris asal meredup, dan garis aksen menunjukkan tempat
tujuan. Baris lain bergeser, dan kalau melewati batas kotak, prioritasnya ikut
berubah. Itu memang disengaja.

Di kanan atas ada tombol riwayat (jam), pengaturan (tiga garis), tema
(matahari/bulan), pratinjau latar, tombol bantuan untuk Bantuan, Filosofi, dan
Kredit, serta × untuk menyembunyikan jendela. Semuanya monokrom dan mengikuti
warna tinta tema. Di panel riwayat, bantuan, pengaturan, dan dialog, tombol
memakai outline yang jelas dan berubah saat hover, jadi aksi tidak tampak
seperti teks biasa; aksi utama tetap terisi tinta. Latar **Meja Kertas** memakai
titik halus berjarak 34 px dan **Lengkung Fokus** memakai pita lengkung; titik
itu tekstur hiasan, bukan penanda data atau status. Tab Kredit memuat asal kata
pungkas:
dari bahasa Jawa, KBBI mencatat `memungkasi` berarti mengakhiri dan
`pungkasan` berarti yang terakhir. P-U-N-G-K-A-S sendiri adalah jembatan
keledai untuk cara kerja, bukan arti harfiahnya. Tab itu juga memuat kontak
`madinalani@gmail.com` dan LinkedIn sebagai tautan yang bisa diklik, serta versi
aplikasi.

## Jalankan

Butuh Windows 10 (21H2+) atau Windows 11, Rust stable, dan Visual Studio Build
Tools dengan komponen C++. Build x86 memakai target `i686-pc-windows-msvc`; build
x64 memakai `x86_64-pc-windows-msvc`.

Jalankan dari root repo di PowerShell:

```powershell
rustup target add x86_64-pc-windows-msvc i686-pc-windows-msvc
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
.\scripts\build-windows.ps1
```

Skrip itu menguji dan membangun kedua arsitektur. Untuk satu arsitektur saja:

```powershell
.\scripts\build-windows.ps1 -Arch x64
.\scripts\build-windows.ps1 -Arch x86 -Run
```

Hasilnya ada di `target\x86_64-pc-windows-msvc\release\pungkas.exe` dan
`target\i686-pc-windows-msvc\release\pungkas.exe`. Build 32-bit berjalan di
Windows 10 32-bit maupun 64-bit; build 64-bit hanya untuk Windows 64-bit.

CI `windows-latest` menguji dan membangun kedua target, lalu mengunggah artifact
`pungkas-windows-x64` dan `pungkas-windows-x86`. Artefaknya bisa diunduh dari
halaman Actions repo ini.

Di Linux, `pungkas-app` hanya mencetak pesan bahwa aplikasi ini khusus Windows.
Logika dan UI tetap bisa dites:

```sh
cargo test --workspace
```

## Struktur

```text
crates/core   logika murni: papan, timer, riwayat, pengaturan, DND
crates/ui     tampilan egui dan teks Indonesia/Inggris
crates/app    shell eframe untuk Windows
docs/mock     mock HTML untuk melihat tampilan tanpa Windows
```

`pungkas-core` tidak tahu soal GUI, Win32, filesystem, atau jaringan. Waktu
masuk lewat `trait Clock`, jadi tes timer tidak bergantung jam asli.

## Data

Semua data lokal di `%APPDATA%\Pungkas\`. Tidak ada telemetri. Satu-satunya
permintaan jaringan adalah pemeriksaan pembaruan ke GitHub. Bagian **Data** di
Pengaturan bisa menghapus riwayat, atau membersihkan log dan unduhan sementara
tanpa menyentuh pengaturan, papan, atau catatan pemulihan DND. Lihat
[PRIVACY.md](PRIVACY.md).

## Mock

Buka `docs/mock/index.html` di browser. Mock ini meniru jendela 420×640:
papan, timer, popup selesai dua langkah, istirahat 10/20/30 menit, riwayat,
undo 5 detik, dan overlay Bantuan / Filosofi / Kredit dalam dua bahasa. Dua
latar (Meja Kertas dan Lengkung Fokus) punya versi terang dan gelap; lengkung
mengikuti geometri mock dan tekstur gelapnya dibuat lebih tegas, dengan satu
tombol tema dan satu tombol latar. Aplikasi mengikuti ukuran, warna, dan
susunan mock ini; rotasi kotak ±0.25° tidak ditiru agar teks tetap tajam. Mock
bukan aplikasi sebenarnya.

## Video simulasi

Video **simulasi antarmuka** (bukan rekaman aplikasi) tersedia sebagai artefak
workflow *Demo video* di halaman [Actions](https://github.com/ASQAL90/Pungkas/actions/workflows/demo.yml):
MP4 60 detik 1280×720, poster JPG, GIF pratinjau, dan contact sheet. Video itu
direkam dari `docs/mock/demo.html` dengan Playwright di GitHub Actions, lalu
dienkode dengan ffmpeg. Alur: papan, timer fokus, peringatan pindah timer,
tema dan latar, konfirmasi selesai, riwayat dengan kalender/salin/ekspor CSV,
Pengaturan (startup, pembaruan, data), lalu Bantuan/Filosofi/Kredit.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).

---

Pungkas is a Windows focus board built with Rust and egui. It stores data
locally and contacts GitHub only to check for updates. The interface is
available in Indonesian and English. Builds are provided for 64-bit (x64) and
32-bit (x86) Windows.

Download the latest ZIP from the [releases page](https://github.com/ASQAL90/Pungkas/releases/latest).
Choose `windows-x64` for 64-bit Windows or `windows-x86` for 32-bit, extract it,
and run `pungkas.exe`. There is no installer. The build is unsigned, so
SmartScreen may warn on first launch; choose **More info**, then **Run anyway**.

While a focus timer runs, a small banner handles DND. **Automatic** is on by
default: Pungkas uses the undocumented `QuietHoursSettings` COM API to turn DND
on for the session, reads the Windows profile back to confirm it, and restores it
when the timer stops. The DND path writes no registry values. The status is
re-checked every 30 seconds while focusing.

If DND fails or is turned off mid-session, a one-line banner shows **DND is
off.** with an **Open settings** button. The banner takes the subtitle's place,
so all eight board rows stay visible without scrolling. The **Automatic**
checkbox can be cleared at any time; Pungkas then only reminds you and leaves
Windows alone. See [`docs/WINDOWS_FOCUS.md`](docs/WINDOWS_FOCUS.md).

A task needs a title. An empty slot, or one containing only spaces, cannot start
a timer and cannot be marked finished; its buttons stay dimmed until the task is
written. Pressing ✓ on a task that has not finished always asks for confirmation
first. If its timer is running, the timer pauses while the dialog is open and
resumes when the dialog is cancelled.

Filled tasks survive closing the app. The board is written to
`%APPDATA%\Pungkas\board.json` whenever it changes, and timers keep counting by
wall clock, so the remaining time is correct when the app is reopened.

Pungkas keeps a single window. Running `pungkas.exe` again does not open another
window; the first instance comes forward. The limit of eight slots is
deliberate: focus on eight written tasks and keep the rest as a work queue rather
than a second window.

Settings offers **Run at Windows startup**, which is on by default. While it is
on, Pungkas writes a single `Pungkas` value under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` containing the application
path; administrator rights are not required. Turning the option off removes that
value. This is the only registry value Pungkas writes. If Windows rejects the
change, a short note appears in Settings and the choice stays as it was.

Updates come from GitHub Releases. Automatic checks are on by default: once at
launch and every 24 hours while the app runs. An automatic result only marks the
Settings icon with a small dot. Opening Settings or pressing **Check for
updates** shows a release dialog with the release summary and the choices
**Update now**, **Later**, and **Ignore this version**. Ignoring skips only that
version; a newer one notifies again, and a manual check still shows the ignored
version so the choice can be changed.

The Updates section always shows **Current version 0.1.0**; when a release is
available it reads `0.1.0 » 0.2.0`. The download is verified with the SHA-256
digest from GitHub, staged separately per architecture, and **Restart** installs
it through a small helper that waits for the old process to exit. If installation
fails, the old build is restored and the reason appears in Settings on the next
launch. There is no silent install and no user data is sent. Releases must be
public so the unauthenticated check can read them.

Settings also has a **Data** section. **Delete history** clears completed
sessions without touching the board; press **Delete all?** once more to confirm.
**Clear cache** removes logs and temporary update downloads, never settings,
board, history, or the DND recovery note. The cache button is held while an
update is unfinished so its staged files are not removed.

Windows decides "when playing a game" from the Xbox Game Bar list plus
fullscreen/Direct3D heuristics. There is no public API for an app to declare
itself a game, so Pungkas does not fake that state. The supported route into
Settings > System > Focus is `FocusSessionManager`, but starting a session
requires a Limited Access token from Microsoft. See
[`docs/WINDOWS_FOCUS.md`](docs/WINDOWS_FOCUS.md).

Pressing ▶ on another slot while a timer runs shows a warning. The old timer
keeps running until the switch is confirmed. Switching focus is treated as a
distraction, so it must be a deliberate choice.

Completed tasks are recorded in a local history capped at 5000 entries. The
clock button at the top right opens that list, newest first. A calendar filters
it by date, ten entries fit on a page, and the filter resets to **All dates**
each time the panel opens. **Copy** puts every entry matching the filter on the
clipboard as one line per task; **Export CSV** saves them through the native
Windows **Save As** dialog, across all matching pages.

For five seconds after a task is recorded, a full-width bar at the bottom offers
**Undo** with a thin progress bar: the newest entry is removed and the task
returns to its slot with its planned duration. Long titles are ellipsized so the
**Undo** button is never pushed out of the bar.

Pungkas does not use the native title bar. A monochrome icon, the name, and drag
dots live in the header, and the whole window moves from that area. The header
mark and toolbar buttons follow the ink of the light or dark theme, which keeps
the chrome quiet without extra colour. The size is fixed. The ×
button hides the window to the tray so the taskbar stays clean; left-clicking the
tray icon or choosing **Open Pungkas** restores it. In Settings, **Close window
to tray** can be turned off, after which × exits. If the tray cannot be created,
× also exits, so the window can never disappear with no way back.

The top-right buttons open the history, settings, switch the theme, switch between the two
backgrounds, open Help, Philosophy, and Credits, and hide the window. The
**Paper Desk** background carries a fine 34 px dot grid and **Focus Arc** carries
concentric bands; both are decorative texture, not data or status markers. The Credits tab records the origin of the
name: `pungkas` is Javanese, and KBBI lists `memungkasi` (to end) and
`pungkasan` (the last). P-U-N-G-K-A-S is a working mnemonic, not the literal
meaning. It also lists `madinalani@gmail.com` and LinkedIn as clickable links,
plus the application version.

On Windows, `.\scripts\build-windows.ps1` builds both architectures:
`target\x86_64-pc-windows-msvc\release\pungkas.exe` and
`target\i686-pc-windows-msvc\release\pungkas.exe`. CI uploads them as the
`pungkas-windows-x64` and `pungkas-windows-x86` artifacts. The 32-bit build runs
on 32-bit and 64-bit Windows 10; the 64-bit build requires 64-bit Windows.
