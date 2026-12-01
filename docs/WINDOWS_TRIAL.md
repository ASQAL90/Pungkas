# Uji Windows: serah terima untuk agen

Dokumen ini untuk siapa pun, manusia atau agen, yang menjalankan Pungkas di PC
Windows. Tujuannya satu: membuktikan build ini jalan, ikonnya benar, dan jalur
DND otomatis hanya mengubah pengaturan saat diminta.

## 1. Prasyarat

- Windows 10 22H2 atau Windows 11. Untuk build 32-bit, Windows 10 32-bit juga
  cukup; build x86 berjalan di Windows 10 32-bit dan 64-bit.
- Rust stable dengan target MSVC:

  ```powershell
  rustup default stable
  rustup target add x86_64-pc-windows-msvc i686-pc-windows-msvc
  ```

- Visual Studio Build Tools dengan "Desktop development with C++". `link.exe`
  dan `rc.exe` harus ada di PATH.

## 2. Build dan unit test

Dari akar repo:

```powershell
.\scripts\build-windows.ps1
```

Itu menguji dan membangun kedua target: `x86_64-pc-windows-msvc` dan
`i686-pc-windows-msvc`.

Hasil yang diharapkan:

| Crate | Test | Jumlah |
|-------|------|-------:|
| `pungkas-core` | domain, timer, DND policy | 48 |
| `pungkas-ui` | widget, tema, bantuan, riwayat, pengaturan, salinan ID/EN | 34 |
| `pungkas-app` | alur review, undo, DND, dan storage | 22 |

Semua harus lulus. Kalau ada yang gagal, berhenti dan laporkan, jangan lanjut ke
uji manual.

Artefak:

- `target\x86_64-pc-windows-msvc\release\pungkas.exe`
- `target\i686-pc-windows-msvc\release\pungkas.exe`

```powershell
Get-Item .\target\*\release\pungkas.exe | ForEach-Object {
  $_.VersionInfo | Select-Object FileVersion, ProductName, FileDescription
}
```

Harapan: `FileVersion 0.1.0`, `ProductName Pungkas`,
`FileDescription Pungkas focus board`, untuk kedua arsitektur.

## 3. Cek DND tanpa UI

Dua flag ini tidak membuka jendela. Keduanya keluar dengan kode 0 kalau berhasil.

```powershell
$exe = ".\target\x86_64-pc-windows-msvc\release\pungkas.exe"

# Baca profil sekarang. Mencetak salah satu dari tiga nama profil.
& $exe --dnd-check

# Nyalakan DND, baca ulang, pulihkan, tulis laporan.
& $exe --dnd-cycle
Get-Content "$env:APPDATA\Pungkas\dnd-check.json"
```

Untuk build x86, ganti `$exe` dengan
`.\target\i686-pc-windows-msvc\release\pungkas.exe`.

Contoh laporan yang lulus:

```json
{"after":"Microsoft.QuietHoursProfile.Unrestricted","before":"Microsoft.QuietHoursProfile.Unrestricted","during":"Microsoft.QuietHoursProfile.PriorityOnly","enabled":true,"ok":true,"restored":true}
```

Kalau `ok` false atau kode keluar bukan 0, salin isi
`%APPDATA%\Pungkas\dnd.log`. File itu berisi HRESULT dari panggilan COM yang
gagal.

`--dnd-cycle` benar-benar menyalakan DND selama sekitar satu detik. Jalankan
saat tidak ada rapat.

## 4. Uji manual

Langkah 4.1–4.6 memakai build x64; build x86 diuji di 4.7. Reset dulu kalau
perlu:

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\Pungkas" -ErrorAction SilentlyContinue
```

### 4.1 Ikon, header, dan jendela

- [ ] Explorer: `pungkas.exe` menampilkan ikon Pungkas yang dipilih, bukan ikon
      bawaan Rust.
- [ ] Taskbar saat aplikasi berjalan: ikon yang sama.
- [ ] Alt + Tab: ikon yang sama.
- [ ] Title bar tidak muncul (jendela tanpa dekorasi), tapi ikon taskbar tetap
      ada.
- [ ] `assets\icon\icon-16.png` masih terbaca sebagai bentuk yang sama, tidak
      jadi kotak warna acak.
- [ ] Di dalam form, ikon Pungkas tampil di kiri nama, bukan kotak kosong.
- [ ] Header kolom Tugas, Timer, Prio, Status terlihat dan lurus dengan isi
      baris.
- [ ] Nama kategori (Lakukan sekarang, Jadwalkan, Delegasikan, Hapus / tunda)
      tampil horizontal di atas tiap kotak, bukan teks vertikal di kiri.
- [ ] Kedelapan slot tampil: dua baris di masing-masing dari empat kategori.
      Kalau jendela dipendekkan atau DPI diperbesar, papan bisa di-scroll dan
      semua slot tetap terjangkau.
- [ ] Dropdown durasi menampilkan angka dan `mnt`, tombol di sebelah jam
      menampilkan ▶ atau ❚❚ (tooltip Mulai/Jeda), dan tombol paling kanan
      berupa ✓ bulat (tooltip dan label aksesibilitas Selesai, bukan OK).
- [ ] Drag nama Pungkas, tagline, atau titik seret memindahkan jendela.
      Jendela tidak bisa di-resize.
- [ ] Klik ×: jendela hilang dari taskbar dan Alt+Tab, ikon tray tetap ada.
- [ ] Klik kiri ikon tray: jendela kembali. Klik kanan: menu berisi
      "Buka Pungkas / Open Pungkas" dan "Keluar / Quit".
- [ ] Matikan **Tutup jendela ke tray** di Pengaturan, lalu klik ×: aplikasi
      keluar.
- [ ] Alt+F4 saat opsi tray aktif menyembunyikan jendela. Tray > Keluar
      benar-benar mengakhiri proses.
- [ ] Mulai timer, sembunyikan ke tray, tunggu sampai habis, lalu buka lagi:
      popup review muncul dan timer mengikuti waktu sebenarnya.

### 4.2 DND manual, default

- [ ] Mulai timer fokus. Banner muncul: "Fokus jalan. Nyalakan DND dari pusat
      notifikasi."
- [ ] Centang **Otomatis** belum aktif.
- [ ] "Buka pengaturan" membuka Settings. Di Windows 11 halaman Focus, di
      Windows 10 Focus assist.
- [ ] Setelah aplikasi ditutup, `%APPDATA%\Pungkas` berisi `settings.json`
      (dan `history.json` kalau sudah ada tugas selesai), tanpa
      `dnd-recovery.json`.

### 4.3 DND otomatis

- [ ] Mulai timer. Centang **Otomatis** di banner.
- [ ] Profil berubah ke `Microsoft.QuietHoursProfile.PriorityOnly`. Cek dengan
      `.\scripts\Get-DndProfile.ps1` atau
      `.\target\release\pungkas.exe --dnd-check`.
- [ ] `dnd-recovery.json` muncul dan berisi `previous_profile`.
- [ ] Hentikan timer. Profil kembali seperti sebelumnya, file recovery hilang.
- [ ] Jeda timer juga memulihkan DND; lanjut lagi menyalakannya kembali.
- [ ] Tutup aplikasi saat DND menyala. Profil dipulihkan.

### 4.4 Riwayat dan undo

- [ ] Tombol jam di kanan atas membuka panel riwayat. Riwayat kosong menampilkan
      "Belum ada riwayat."
- [ ] Tekan ✓ pada tugas yang belum selesai. Tugas hilang dari papan, toast
      "Tugas selesai" muncul dengan tombol Batalkan (5) yang menghitung turun.
- [ ] Tekan Batalkan sebelum 5 detik. Entri riwayat terbaru hilang dan tugas
      kembali ke slot yang sama dengan durasi rencananya, timer diam.
- [ ] Selesaikan tugas lewat review dua langkah. Entri baru muncul paling atas
      di panel riwayat, lengkap dengan waktu lokal, rencana, dan menit fokus.
- [ ] Selesaikan tugas, isi ulang slot yang sama dengan judul baru, lalu tekan
      Batalkan. Judul baru tidak tertimpa; tugas yang dibatalkan masuk ke slot
      kosong pertama.
- [ ] Tunggu lebih dari 5 detik. Toast hilang dan entri tetap ada.
- [ ] Tutup lalu buka aplikasi. Isi riwayat tetap ada dari `history.json`.
- [ ] Hapus `history.json` saat aplikasi tertutup, lalu buka lagi. Riwayat
      kosong, aplikasi tetap jalan.

### 4.5 Kasus tepi

- [ ] DND sudah menyala sebelum sesi. Setelah sesi selesai, DND tetap menyala.
      Pungkas tidak mematikannya.
- [ ] Selama sesi, ubah profil sendiri ke `AlarmsOnly` lewat Settings. Saat sesi
      selesai, Pungkas membiarkan `AlarmsOnly`.
- [ ] Bunuh proses dengan Task Manager saat DND menyala. Jalankan lagi. DND
      dipulihkan dari `dnd-recovery.json`.
- [ ] Set `dnd_mode` ke `automatic` di `settings.json`, jalankan aplikasi, dan
      pastikan tidak ada crash walau COM gagal.
- [ ] Timer selesai saat DND aktif: popup review tetap muncul di atas.
- [ ] Ganti bahasa ID/EN saat banner terlihat: teks banner ikut berganti.

### 4.6 Tema, latar, dan bantuan

- [ ] Tombol matahari/bulan mengganti tema terang dan gelap. Pilihan bertahan
      setelah aplikasi ditutup dan dibuka lagi.
- [ ] Tombol A/B mengganti latar Meja Kertas dan Lengkung Fokus. Keduanya punya
      versi terang dan gelap.
- [ ] Empat kotak prioritas tetap berbeda warna dan terbaca di kedua tema.
- [ ] Tombol `?` membuka Bantuan, Filosofi, dan Kredit. Tombol × dan Escape
      menutup modal tanpa menutup aplikasi.
- [ ] Tab Kredit menyebut asal kata `pungkas` dari bahasa Jawa serta KBBI/KBJI.
- [ ] Ganti bahasa saat modal terbuka: judul dan isi modal ikut berganti.
- [ ] Ganti bahasa, tutup aplikasi, buka lagi: bahasa terakhir tetap dipakai.

### 4.7 Build x86 (32-bit)

Jalankan di Windows 10 32-bit, atau di Windows 64-bit lewat WOW64.

- [ ] `tasklist /fi "imagename eq pungkas.exe"` menunjukkan proses berjalan, dan
      Task Manager menandainya `(32 bit)`.
- [ ] Explorer, taskbar, dan Alt + Tab memakai ikon Pungkas yang sama.
- [ ] Timer 25/30/60 menit berjalan dan selesai tepat waktu setelah sleep/lanjut.
- [ ] Popup review dua langkah, riwayat, dan undo 5 detik bekerja seperti build
      x64, termasuk pemulihan ke slot kosong pertama.
- [ ] `pungkas.exe --dnd-check` dan `--dnd-cycle` keluar dengan kode 0, dan
      `dnd-check.json` berisi `"ok":true`.
- [ ] `settings.json` dan `history.json` dari build x64 tetap terbaca. Format
      datanya tidak bergantung arsitektur.
- [ ] Tidak ada error "not a valid Win32 application" saat dijalankan di
      Windows 10 32-bit.

## 5. Yang dikirim balik

Isi ini, lalu kirim apa adanya:

```text
Windows        : 10 / 11, build .... (32-bit / 64-bit)
Arsitektur     : x64 / x86 / keduanya
Rust           : ....
Unit test      : lulus / gagal (sebutkan yang gagal; sebutkan targetnya)
--dnd-check    : ....
--dnd-cycle    : .... (tempel isi dnd-check.json)
Ikon           : lulus / gagal (sebutkan tempat yang gagal)
Jendela/tray   : lulus / gagal (drag, ×, taskbar, tray, resize)
Manual 4.2     : lulus / gagal (....)
Otomatis 4.3   : lulus / gagal (....)
Riwayat 4.4    : lulus / gagal (....)
Kasus tepi 4.5 : lulus / gagal (....)
Tema 4.6       : lulus / gagal (....)
x86 4.7        : lulus / gagal / tidak diuji (....)
dnd.log        : kosong / tempel 10 baris terakhir
Catatan        : ....
```

Kalau ada yang gagal, sertakan langkah persisnya dan waktu kejadian. Jangan
membersihkan `dnd.log` sebelum dilaporkan.

## 6. Batas yang diketahui

- Interface COM-nya tidak resmi. Kalau Microsoft mengubahnya, `--dnd-check`
  akan keluar dengan kode 2 dan aplikasi kembali ke mode manual.
- Indikator DND di taskbar bisa terlambat berubah, karena Explorer meng-cache
  statusnya. Yang penting profil dan penegakan notifikasi benar.
- Windows 10 memakai nama halaman Settings yang berbeda. Itu bukan bug Pungkas.
- Jalur LAF (`FocusSessionManager.TryStartFocusSession`) tidak dipakai. Butuh
  token dari Microsoft.
