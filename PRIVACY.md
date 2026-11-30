# Privasi

Pungkas tidak mengirim data ke mana pun.

- Tidak ada telemetri, analitik, iklan, atau pemeriksaan versi.
- Tidak ada koneksi jaringan. Aplikasi tidak membuka socket.
- Tidak ada akun dan tidak ada login.

## Yang disimpan

Hanya di komputer ini, di `%APPDATA%\Pungkas\`:

| File | Isi |
|------|-----|
| `state.json` | Delapan slot, judul tugas, durasi, state timer |
| `settings.json` | Tema, bahasa, opasitas, hotkey, pilihan DND, bunyi, toast |
| `history.json` | Tugas yang selesai: judul, waktu lokal, durasi rencana dan fokus (maks 5000) |
| `logs/` | Log lokal untuk mencari masalah |

File ditulis atomik (tulis sementara, lalu rename). Tidak ada data yang
dikirim keluar dari folder itu.

## Menghapus data

Tutup Pungkas, lalu hapus folder `%APPDATA%\Pungkas\`. Semua tugas, pengaturan,
dan riwayat hilang. Tidak ada salinan di tempat lain.

## Lisensi pihak ketiga

Pungkas memakai pustaka open source (egui, serde, chrono, dan lain-lain).
Daftar dan lisensinya ada di `THIRD_PARTY_NOTICES.md`.
