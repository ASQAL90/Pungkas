# Privasi

Pungkas tidak mengirim data pengguna ke mana pun. Satu-satunya koneksi keluar
adalah pemeriksaan pembaruan ke GitHub.

- Tidak ada telemetri, analitik, iklan, atau akun.
- Tidak ada login dan tidak ada ID perangkat.
- Pemeriksaan pembaruan meminta
  `https://api.github.com/repos/ASQAL90/Pungkas/releases/latest` dengan
  User-Agent `Pungkas-updater`. Pemeriksaan otomatis berjalan sekali saat
  aplikasi dibuka dan setiap 24 jam selama aplikasi berjalan; bisa dimatikan di
  Pengaturan. Seperti membuka situs web, GitHub melihat alamat IP dan User-Agent
  koneksi itu.
- Judul tugas, riwayat, pengaturan, dan berkas lokal tidak ikut dikirim.
- Unduhan pembaruan diambil dari aset rilis GitHub dan diverifikasi dengan
  SHA-256 sebelum dipasang.
- Tanpa jaringan, semua fitur papan dan timer tetap berjalan; hanya pembaruan
  yang tidak tersedia.

## Yang disimpan

Hanya di komputer ini, di `%APPDATA%\Pungkas\`:

| File | Isi |
|------|-----|
| `settings.json` | Tema, bahasa, latar, pilihan DND, tray, startup Windows, pemeriksaan pembaruan |
| `board.json` | Delapan slot: judul, durasi, dan status timer |
| `history.json` | Tugas yang selesai: judul, waktu lokal, durasi rencana dan fokus (maks 5000) |
| `dnd-recovery.json` | Profil DND sementara, kalau sesi fokus berakhir tidak normal |
| `update/<arch>/` | Unduhan pembaruan yang belum dipasang dan catatan galat helper |

File ditulis atomik (tulis sementara, lalu rename). Tidak ada data yang
dikirim keluar dari folder itu, kecuali permintaan pembaruan di atas.

## Menghapus data

Tutup Pungkas, lalu hapus folder `%APPDATA%\Pungkas\`. Semua tugas, pengaturan,
riwayat, dan unduhan pembaruan hilang. Tidak ada salinan di tempat lain.

## Lisensi pihak ketiga

Pungkas memakai pustaka open source (egui, serde, chrono, zip, sha2, dan
lain-lain). Daftar dan lisensinya ada di `THIRD_PARTY_NOTICES.md`.
