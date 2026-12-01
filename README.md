<p align="center"><img src="assets/icon/icon-256.png" alt="Ikon Pungkas" width="128"></p>

# Pungkas

Papan fokus untuk Windows. Delapan slot, empat kotak prioritas, satu timer.
Dibuat dengan Rust dan egui. Tanpa WebView, tanpa Electron, tanpa jaringan.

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

Prioritasnya sederhana:

| Kotak | Arti | Yang dikerjakan |
|-------|------|-----------------|
| Q1 | Penting + mendesak | Sekarang |
| Q2 | Penting, tidak mendesak | Dijadwalkan |
| Q3 | Tidak penting, mendesak | Didelegasikan |
| Q4 | Tidak penting, tidak mendesak | Dibuang atau ditunda |

Pindah baris dengan ▲ ▼. Kalau melewati batas kotak, prioritasnya ikut berubah.
Itu memang disengaja.

Di kanan atas ada tombol riwayat (jam), tema (matahari/bulan), latar A/B, dan
tombol `?` untuk Bantuan, Filosofi, dan Kredit. Tab Kredit memuat asal kata pungkas:
dari bahasa Jawa, KBBI mencatat `memungkasi` berarti mengakhiri dan
`pungkasan` berarti yang terakhir. P-U-N-G-K-A-S sendiri adalah jembatan
keledai untuk cara kerja, bukan arti harfiahnya.

## Jalankan

Butuh Windows 10 (21H2+) atau Windows 11, Rust stable, dan Visual Studio Build
Tools dengan komponen C++.

Jalankan dari root repo di PowerShell:

```powershell
rustup default stable
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p pungkas-app --release
```

Hasilnya ada di `target\release\pungkas.exe`. Untuk melihat langsung tanpa
langkah build terpisah, pakai `cargo run -p pungkas-app --release`.

CI `windows-latest` menjalankan tes dan build yang sama, lalu mengunggah
`pungkas.exe` sebagai artifact `pungkas-windows-x64`. Artifact bisa diunduh
dari halaman run GitHub Actions setelah repo punya remote dan push.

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
satu tombol tema dan satu tombol latar. Mock bukan aplikasi sebenarnya.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).

---

Pungkas is a Windows focus board built with Rust and egui. It stores data
locally and never uses the network. The interface is available in Indonesian
and English.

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

The top-right buttons open the history, switch the theme, switch between the two
backgrounds, and open Help, Philosophy, and Credits. The Credits tab records the origin of the
name: `pungkas` is Javanese, and KBBI lists `memungkasi` (to end) and
`pungkasan` (the last). P-U-N-G-K-A-S is a working mnemonic, not the literal
meaning.

On Windows, `cargo build -p pungkas-app --release` writes
`target\release\pungkas.exe`. CI uploads the same binary as the
`pungkas-windows-x64` artifact.
