# Pungkas — catatan teknis

Dokumen ini untuk pengembang. Kalau hanya mau memakai aplikasinya, cukup baca
[README](../README.md) atau situs [asqal90.github.io/Pungkas](https://asqal90.github.io/Pungkas/).

## Ringkasan

Papan fokus kecil untuk Windows: delapan slot, empat kotak prioritas, satu
timer. Dibangun dengan Rust dan egui (eframe 0.37), tanpa WebView dan tanpa
Electron. Data lokal di `%APPDATA%\Pungkas\`. Satu-satunya koneksi jaringan
adalah pemeriksaan pembaruan ke GitHub Releases.

Build: x64 dan x86 (portable ZIP). Rilis dibuat oleh workflow `Release` di
GitHub Actions, dengan aset `Pungkas-<versi>-windows-x64.zip`,
`Pungkas-<versi>-windows-x86.zip`, dan `SHA256SUMS.txt` di root rilis.

## Struktur

```text
crates/core   logika murni: papan, timer, riwayat, pengaturan, DND
crates/ui     tampilan egui dan teks Indonesia/Inggris
crates/app    shell eframe untuk Windows
docs/mock     tiruan tampilan HTML + panggung video simulasi
site/         situs GitHub Pages (asqal90.github.io/Pungkas)
```

`pungkas-core` tidak tahu soal GUI, Win32, filesystem, atau jaringan. Waktu
masuk lewat `trait Clock`, jadi tes timer tidak bergantung jam asli.

## Membangun

Butuh Windows 10 (21H2+) atau Windows 11, Rust stable, dan Visual Studio Build
Tools dengan komponen C++. Build x86 memakai target `i686-pc-windows-msvc`;
build x64 memakai `x86_64-pc-windows-msvc`.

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

Hasilnya di `target\x86_64-pc-windows-msvc\release\pungkas.exe` dan
`target\i686-pc-windows-msvc\release\pungkas.exe`. Build 32-bit berjalan di
Windows 10 32-bit maupun 64-bit; build 64-bit hanya untuk Windows 64-bit.

CI `windows-latest` menguji dan membangun kedua target, lalu mengunggah artifact
`pungkas-windows-x64` dan `pungkas-windows-x86`. Di Linux, `pungkas-app` hanya
mencetak pesan bahwa aplikasi ini khusus Windows; logika dan UI tetap bisa
dites dengan `cargo test --workspace`.

## Perilaku yang dijamin

- **Judul wajib diisi.** Slot kosong atau berisi spasi saja tidak bisa memulai
  timer dan tidak bisa menandai selesai; tombol tampil redup. Menekan ✓ pada
  tugas yang belum selesai selalu meminta konfirmasi. Kalau timer sedang jalan,
  timer dijeda selama dialog terbuka dan lanjut lagi bila dibatalkan.
- **Satu jendela, satu instance.** Menjalankan `pungkas.exe` lagi tidak membuat
  jendela baru; instance pertama dibawa ke depan. Tombol × menyembunyikan
  jendela ke tray (bisa dimatikan di Pengaturan). Kalau tray gagal dibuat, ×
  langsung keluar.
- **Timer tahan penutupan.** Papan disimpan di `%APPDATA%\Pungkas\board.json`
  setiap kali berubah, dan timer menghitung dengan jam dinding, jadi sisa
  waktunya benar saat aplikasi dibuka lagi.
- **Startup Windows.** Opsi **Jalankan saat Windows menyala** (default: aktif)
  menulis satu nilai `Pungkas` di
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` berisi path aplikasi;
  tidak perlu hak administrator. Ini satu-satunya registry yang ditulis Pungkas.
  Kalau Windows menolak, catatan singkat muncul di Pengaturan.
- **DND otomatis.** **Otomatis** aktif secara default: memakai COM
  `QuietHoursSettings` yang tidak resmi untuk menyalakan DND selama timer fokus,
  membaca profil Windows kembali untuk memastikan benar-benar aktif, lalu
  memulihkannya saat timer berhenti. Jalur DND tidak menulis registry. Status
  dibaca ulang tiap 30 detik selama fokus. Kalau gagal, banner satu baris
  menampilkan **DND belum aktif.** dengan tombol **Buka pengaturan**; banner
  memakai tempat subjudul jadi delapan baris papan tetap terlihat. Detail dan
  risiko: [`WINDOWS_FOCUS.md`](WINDOWS_FOCUS.md).
- **Selesai dua langkah + undo 5 detik.** Konfirmasi dulu, lalu ada bilah
  **Batalkan** dengan progres selama 5 detik; entri terbaru dihapus dan tugas
  kembali ke slot dengan durasi rencana. Judul panjang dipotong elipsis agar
  tombol tidak terdorong keluar.
- **Istirahat.** Timer habis: tawaran istirahat 10 menit; dua timer habis untuk
  tugas yang sama di hari yang sama: 20 atau 30 menit.
- **Pindah timer.** Menekan ▶ di slot lain saat satu timer berjalan memunculkan
  peringatan; timer lama tetap jalan sampai perpindahan dikonfirmasi.
- **Drag prioritas.** Hanya titik di kiri baris yang bisa memulai seret; saat
  diseret ada bayangan baris, baris asal meredup, dan garis aksen menunjukkan
  tujuan. Melewati batas kotak mengubah prioritas.

## Riwayat dan ekspor

Tugas selesai dicatat di riwayat lokal, maksimal 5000 entri. Panel riwayat:
terbaru di atas, filter kalender per tanggal, 10 entri per halaman, filter
kembali ke **Semua tanggal** setiap kali dibuka. Kalender menandai hari yang
punya riwayat dengan titik, menyorot Sabtu/Minggu, dan menandai hari ini.

**Salin** menyalin entri yang cocok dengan filter sebagai teks satu baris per
tugas (stempel waktu — judul · menit rencana · menit fokus). **Ekspor CSV**
menyimpannya lewat dialog **Simpan sebagai** bawaan Windows; format:
`completed_at,title,planned_minutes,focused_minutes` dengan BOM UTF-8, mengikuti
filter tanggal dan mencakup semua halaman.

## Pembaruan

- Pemeriksaan otomatis (default aktif): sekali saat dibuka, lalu tiap 24 jam.
- Hasil otomatis hanya menandai ikon Pengaturan dengan titik kecil; dialog rilis
  muncul saat Pengaturan dibuka atau tombol **Periksa pembaruan** ditekan.
- Dialog rilis: ringkasan catatan rilis + **Perbarui sekarang**, **Nanti**,
  **Abaikan versi ini**. Versi yang diabaikan dilewati sampai versi lebih baru
  muncul; pemeriksaan manual tetap menampilkannya.
- Bagian Pembaruan menampilkan **Versi saat ini 0.1.1**; kalau ada rilis baru,
  tampil `0.1.1 » 0.2.0`.
- Unduhan diverifikasi SHA-256 dari GitHub, disimpan terpisah per arsitektur,
  lalu **Mulai ulang** memasang lewat helper yang menunggu proses lama keluar.
  Gagal pasang: build lama dipulihkan, alasan muncul di Pengaturan saat dibuka
  lagi. Tidak ada pemasangan diam-diam. Rilis harus publik agar pemeriksaan
  tanpa login berjalan.

## Data

**Hapus riwayat** mengosongkan catatan selesai tanpa mengubah papan; klik dua
kali (konfirmasi **Yakin hapus?**). **Bersihkan cache** menghapus log dan
unduhan pembaruan sementara, bukan pengaturan, papan, riwayat, atau catatan
pemulihan DND. Tombol cache ditahan selama pembaruan belum selesai.

## Batasan yang disengaja

Windows menentukan "sedang bermain game" lewat daftar Xbox Game Bar dan deteksi
fullscreen/Direct3D. Tidak ada API resmi untuk mengaku sebagai game, jadi
Pungkas tidak memalsukan status itu. Jalur resmi ke Settings > System > Focus
adalah `FocusSessionManager`, tetapi memulai sesi Focus butuh token Limited
Access dari Microsoft. Analisis lengkap: [`WINDOWS_FOCUS.md`](WINDOWS_FOCUS.md).

Keputusan desain lain: [`DECISIONS.md`](DECISIONS.md), pengujian:
[`TESTING.md`](TESTING.md).

## Mock dan video simulasi

`docs/mock/index.html` adalah tiruan tampilan untuk melihat tata letak, warna,
dan alur menu tanpa Windows. `demo.html` membungkus mock itu menjadi panggung
1280×720 untuk video **simulasi antarmuka** (bukan rekaman aplikasi asli);
direkam dengan Playwright + ffmpeg di workflow `Demo video`, hasilnya di
artefak workflow dan di rilis v0.1.0. Detail: [`docs/mock/README.md`](../docs/mock/README.md).

Situs `site/` dideploy ke GitHub Pages oleh workflow `Pages` (push ke `main`
dengan perubahan di `site/**`).
