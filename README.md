<p align="center"><img src="assets/icon/icon-256.png" alt="Ikon Pungkas" width="128"></p>

# Pungkas

Papan fokus untuk Windows. Delapan slot, empat kotak prioritas, satu timer.
Dibuat dengan Rust dan egui. Tanpa WebView, tanpa Electron, tanpa jaringan.
Tersedia build 64-bit (x64) dan 32-bit (x86).

**Status:** pengembangan lokal. Belum ada rilis publik.

## Kenapa

Papan tulis kecil di desktop. Isi tugas, pilih durasi, tekan ▶. Selesai satu,
tekan ✓. Pungkas berarti selesai.

Kalau timer habis, Pungkas bertanya dulu: tugas ini sudah selesai? Tekan
"Sudah selesai" sekali untuk bersiap, lalu sekali lagi untuk mengakhiri. Kalau
belum, ambil istirahat 10 menit untuk mengumpulkan niat. Dua timer habis untuk
tugas yang sama di hari yang sama menawarkan istirahat 20 atau 30 menit.

Saat timer fokus berjalan, banner kecil mengingatkan untuk menyalakan DND.
Secara default Pungkas tidak mengubah pengaturan Windows; tombolnya membuka
halaman Focus Assist / DND di Settings. Tidak ada registry yang ditulis.

Ada satu opsi eksperimental: centang **Otomatis** di banner. Pungkas lalu
memakai COM `QuietHoursSettings` yang tidak resmi untuk menyalakan DND selama
timer fokus, dan memulihkannya saat timer berhenti. Default-nya mati. Kalau
panggilan gagal, Pungkas kembali ke pengingat manual. Detail dan risiko ada di
[`docs/WINDOWS_FOCUS.md`](docs/WINDOWS_FOCUS.md).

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
kanan atas membuka daftar itu, terbaru di atas. Selama 5 detik setelah pencatatan,
toast di bawah menawarkan **Batalkan**: entri terbaru dihapus dan tugas kembali ke
slotnya dengan durasi rencana.

Jendela Pungkas tidak memakai title bar bawaan. Ikon, nama, dan titik seret ada
di header, dan jendela bisa dipindah dari area itu. Ukurannya tetap, tidak bisa
di-resize. Tombol × menyembunyikan jendela ke tray supaya taskbar bersih; klik
kiri ikon tray atau menu **Buka Pungkas** mengembalikannya. Di Pengaturan, opsi
**Tutup jendela ke tray** bisa dimatikan, dan × langsung keluar. Kalau tray gagal
dibuat, × juga keluar supaya jendela tidak pernah hilang tanpa jalan kembali.

Prioritasnya sederhana:

| Kotak | Arti | Yang dikerjakan |
|-------|------|-----------------|
| Q1 | Penting + mendesak | Sekarang |
| Q2 | Penting, tidak mendesak | Dijadwalkan |
| Q3 | Tidak penting, mendesak | Didelegasikan |
| Q4 | Tidak penting, tidak mendesak | Dibuang atau ditunda |

Pindah baris dengan ▲ ▼. Kalau melewati batas kotak, prioritasnya ikut berubah.
Itu memang disengaja.

Di kanan atas ada tombol riwayat (jam), pengaturan (tiga garis), tema
(matahari/bulan), latar A/B, tombol `?` untuk Bantuan, Filosofi, dan Kredit, serta
× untuk menyembunyikan jendela. Tab Kredit memuat asal kata pungkas:
dari bahasa Jawa, KBBI mencatat `memungkasi` berarti mengakhiri dan
`pungkasan` berarti yang terakhir. P-U-N-G-K-A-S sendiri adalah jembatan
keledai untuk cara kerja, bukan arti harfiahnya.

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
`pungkas-windows-x64` dan `pungkas-windows-x86`. Artifact bisa diunduh dari
halaman run GitHub Actions setelah repo punya remote dan push.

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

Semua data lokal di `%APPDATA%\Pungkas\`. Tidak ada telemetri dan tidak ada
permintaan jaringan. Lihat [PRIVACY.md](PRIVACY.md).

## Mock

Buka `docs/mock/index.html` di browser. Mock ini meniru jendela 420×640:
papan, timer, popup selesai dua langkah, istirahat 10/20/30 menit, riwayat,
undo 5 detik, dan overlay Bantuan / Filosofi / Kredit dalam dua bahasa. Dua
latar (Meja Kertas dan Lengkung Fokus) punya versi terang dan gelap, dengan
satu tombol tema dan satu tombol latar. Aplikasi mengikuti ukuran, warna, dan
susunan mock ini; rotasi kotak ±0.25° tidak ditiru agar teks tetap tajam. Mock
bukan aplikasi sebenarnya.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).

---

Pungkas is a Windows focus board built with Rust and egui. It stores data
locally and never uses the network. The interface is available in Indonesian
and English. Builds are provided for 64-bit (x64) and 32-bit (x86) Windows.

While a focus timer runs, a small banner reminds you to turn on DND. Pungkas
does not change Windows settings; the button opens the Focus Assist / DND page.
No registry values are written.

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
clock button at the top right opens that list, newest first. For five seconds
after a task is recorded, a toast at the bottom offers **Undo**: the newest entry
is removed and the task returns to its slot with its planned duration.

Pungkas does not use the native title bar. The icon, name, and drag dots live in
the header, and the whole window moves from that area. The size is fixed. The ×
button hides the window to the tray so the taskbar stays clean; left-clicking the
tray icon or choosing **Open Pungkas** restores it. In Settings, **Close window
to tray** can be turned off, after which × exits. If the tray cannot be created,
× also exits, so the window can never disappear with no way back.

The top-right buttons open the history, settings, switch the theme, switch between the two
backgrounds, open Help, Philosophy, and Credits, and hide the window. The Credits tab records the origin of the
name: `pungkas` is Javanese, and KBBI lists `memungkasi` (to end) and
`pungkasan` (the last). P-U-N-G-K-A-S is a working mnemonic, not the literal
meaning.

On Windows, `.\scripts\build-windows.ps1` builds both architectures:
`target\x86_64-pc-windows-msvc\release\pungkas.exe` and
`target\i686-pc-windows-msvc\release\pungkas.exe`. CI uploads them as the
`pungkas-windows-x64` and `pungkas-windows-x86` artifacts. The 32-bit build runs
on 32-bit and 64-bit Windows 10; the 64-bit build requires 64-bit Windows.
