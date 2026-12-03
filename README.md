<p align="center"><img src="assets/icon/icon-256.png" alt="Ikon Pungkas" width="128"></p>

# Pungkas

[![Rilis terbaru](https://img.shields.io/github/v/release/asqal90/Pungkas?label=rilis%20terbaru)](https://github.com/ASQAL90/Pungkas/releases/latest)
[![Unduh](https://img.shields.io/badge/unduh-Windows%2010%2F11-0078D6?logo=windows&logoColor=white)](https://github.com/ASQAL90/Pungkas/releases/latest)
[![Situs](https://img.shields.io/badge/situs-asqal90.github.io%2FPungkas-0e9f6e)](https://asqal90.github.io/Pungkas/)
[![Lisensi](https://img.shields.io/badge/lisensi-MIT-blue.svg)](LICENSE)

Papan tulis kecil di desktop Windows. Tulis delapan tugas, pilih yang paling
penting, lalu kerjakan satu per satu sampai selesai. Semua data tetap di
komputer sendiri.

## Ceritanya kenapa saya bikin ini

Daftar tugas saya biasanya panjang banget. Semakin panjang, semakin bingung
mau mulai dari mana — ujung-ujungnya malah buka-buka media sosial. Papan
tulis fisik pernah membantu, tapi saya tidak selalu duduk di meja yang sama.

Jadi saya buat Pungkas: delapan slot saja. Isi yang penting dulu, sisanya
masuk antrian. Ketika satu timer fokus berjalan, notifikasi Windows diredam
dulu supaya tidak mengalihkan. Kalau sudah selesai, tugas itu beres dan
keluar dari papan. Selesai satu, lanjut satu. Pungkas berarti *selesai*.

## Cara pakai

1. Unduh ZIP dari [halaman rilis](https://github.com/ASQAL90/Pungkas/releases/latest), lalu ekstrak ke folder sendiri.
2. Jalankan `pungkas.exe`. Tidak perlu dipasang, tidak perlu akun.
3. Tulis tugas di baris yang kosong, pilih berapa lama, tekan ▶.
4. Kerjakan sampai timer habis. Pungkas bertanya: sudah selesai? Kalau belum, istirahat 10 menit dulu.

## Yang bisa dilakukan

- **Delapan slot, empat kotak prioritas.** Penting dan mendesak dikerjakan
  sekarang; yang lain dijadwalkan, didelegasikan, atau dibuang. Semua baris
  kelihatan tanpa scroll.
- **Satu timer fokus.** 30–120 menit. Mau pindah ke tugas lain? Pungkas tanya
  dulu, biar tidak asal memotong fokus.
- **Notifikasi diredam otomatis.** Selama timer jalan, DND Windows ikut
  menyala. Selesai timer, kembali seperti semula.
- **Selesai itu dua langkah.** Timer habis, tekan "Sudah selesai" sekali untuk
  bersiap, sekali lagi untuk mengakhiri. Ada 5 detik untuk membatalkan kalau
  salah tekan.
- **Riwayat di komputer sendiri.** Tugas selesai tercatat. Bisa dicari per
  tanggal, disalin, atau diekspor sebagai berkas CSV. Tidak dikirim ke mana-mana.
- **Dua bahasa.** Indonesia dan Inggris, tinggal klik tombol di pojok kanan atas.
- **Tampilan yang tenang.** Terang atau gelap, latar meja kertas atau lengkung
  fokus. Semua ikon satu warna, tidak ada yang berteriak.

## Tangkapan layar

Gambar di bawah diambil dari simulasi antarmuka; tampilan asli di Windows akan
saya tambahkan begitu ada PC Windows di tangan.

| | |
| --- | --- |
| [![Papan](/ASQAL90/Pungkas/raw/main/site/shots/papan.png)](/ASQAL90/Pungkas/blob/main/site/shots/papan.png) | [![Timer](/ASQAL90/Pungkas/raw/main/site/shots/timer.png)](/ASQAL90/Pungkas/blob/main/site/shots/timer.png) |
| Papan dengan delapan slot | Timer fokus berjalan |

## Video simulasi antarmuka

Bukan rekaman aplikasi asli, melainkan simulasi yang direkam dari tiruan
tampilan. [Tonton videonya (60 detik, MP4)](https://github.com/ASQAL90/Pungkas/releases/latest/download/pungkas-0.1.0-demo.mp4) —
alurnya persis seperti di atas: papan, timer, konfirmasi selesai, riwayat,
pengaturan, dan bantuan.

## Unduh

Ambil ZIP di [halaman rilis](https://github.com/ASQAL90/Pungkas/releases/latest).
Pilih `windows-x64` untuk Windows 64-bit, atau `windows-x86` untuk 32-bit.
Ekstrak ke folder sendiri, lalu jalankan `pungkas.exe`.

Build ini belum ditandatangani, jadi SmartScreen mungkin memberi peringatan
saat pertama dibuka; pilih **More info**, lalu **Run anyway**. Untuk memastikan
unduhan tidak rusak, cocokkan dengan `SHA256SUMS.txt` di rilis yang sama.

## Privasi

Semua data disimpan di komputer sendiri (`%APPDATA%\Pungkas\`). Tidak ada
akun, tidak ada telemetri. Satu-satunya koneksi ke internet adalah untuk
memeriksa pembaruan dari GitHub. Lihat [PRIVACY.md](PRIVACY.md).

## Untuk pengembang

Pungkas dibangun dengan Rust dan egui untuk Windows 10/11. Kalau tertarik
melihat kode, mulai dari [README teknis](docs/README_TEKNIS.md) — cara
membangun, struktur proyek, dan catatan pengembangan lainnya.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).

---

Pungkas is a small focus board for Windows. Write eight tasks, pick the most
important one, and finish them one by one. All data stays on your computer.
Built with Rust and egui.
