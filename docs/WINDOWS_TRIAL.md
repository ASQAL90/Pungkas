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
| `pungkas-core` | domain, timer, DND policy, pengaturan, riwayat | 69 |
| `pungkas-ui` | widget, tema, bantuan, riwayat, pengaturan, pembaruan, data | 61 |
| `pungkas-app` | alur review, undo, DND, storage, dan data | 33 |
| `pungkas` (bin) | startup Run dan pembaruan | 16 |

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
- [ ] Di dalam form, pita Pungkas tampil monokrom di kiri nama, bukan kotak
      kosong. Warnanya mengikuti tinta tema: gelap di tema terang, terang di
      tema gelap.
- [ ] Semua tombol toolbar (×, pengaturan, bantuan, riwayat, bahasa, latar,
      tema) monokrom dan ikut berubah saat tema diganti. Saat pointer hover,
      latar chip menjadi tinta dan ikon berbalik ke warna latar.
- [ ] Header kolom Tugas, Timer, Prio, Status terlihat dan lurus dengan isi
      baris.
- [ ] Nama kategori (Lakukan sekarang, Jadwalkan, Delegasikan, Hapus / tunda)
      tampil horizontal di atas tiap kotak, bukan teks vertikal di kiri.
- [ ] Kedelapan slot dan header kolom tampil penuh pada 420×640 tanpa scroll;
      baris ke-8 tidak terpotong di tepi bawah.
- [ ] Dropdown durasi menampilkan angka dan `mnt`, tombol di sebelah jam
      menampilkan ▶ atau ❚❚ (tooltip Mulai/Jeda), dan tombol paling kanan
      berupa ✓ bulat (tooltip dan label aksesibilitas Selesai, bukan OK).
- [ ] Slot kosong atau berisi spasi saja: tombol ▶ dan ✓ tampil redup dan tidak
      memulai timer atau menyelesaikan tugas. Isi judul, keduanya aktif.
- [ ] Menekan ▶ pada slot kosong tidak menjeda timer lain yang sedang berjalan.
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
- [ ] Jalankan `pungkas.exe` lagi saat jendela terbuka: tidak ada jendela kedua,
      jendela pertama kembali ke depan.
- [ ] Sembunyikan jendela ke tray, lalu jalankan `pungkas.exe` lagi: jendela
      yang sama muncul kembali.
- [ ] Buka Pengaturan: **Jalankan saat Windows menyala** tercentang secara
      default.
- [ ] Di `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ada nilai
      `Pungkas` berisi path exe yang dikutip. Nilai program lain tetap ada.
- [ ] Hapus centang opsi itu: hanya nilai `Pungkas` yang hilang.
- [ ] Centang lagi, lalu login ulang atau restart Windows: Pungkas terbuka
      otomatis, dan peluncuran kedua tidak membuat jendela baru.

### 4.2 DND otomatis, default

- [ ] Mulai timer fokus. Centang **Otomatis** sudah aktif tanpa disentuh.
- [ ] Banner menampilkan "DND aktif selama fokus." dan Windows benar-benar diam.
- [ ] Profil berubah ke `Microsoft.QuietHoursProfile.PriorityOnly`. Cek dengan
      `.\scripts\Get-DndProfile.ps1` atau
      `.\target\release\pungkas.exe --dnd-check`.
- [ ] `dnd-recovery.json` muncul dan berisi `previous_profile`.
- [ ] Matikan DND dari Windows saat timer berjalan. Dalam ±30 detik banner
      berubah menjadi catatan satu baris "DND belum aktif." beserta tombol
      **Buka pengaturan**, tanpa memenuhi papan dan tanpa menggulir baris ke-8.
- [ ] "Buka pengaturan" membuka Settings. Di Windows 11 halaman Focus, di
      Windows 10 Focus assist.
- [ ] Hentikan timer. Profil kembali seperti sebelumnya, file recovery hilang.
- [ ] Jeda timer juga memulihkan DND; lanjut lagi menyalakannya kembali.
- [ ] Tutup aplikasi saat DND menyala. Profil dipulihkan.

### 4.3 DND manual

- [ ] Hapus centang **Otomatis** di banner. Pungkas berhenti menyentuh DND.
- [ ] Banner kembali menjadi pengingat satu baris: "Fokus jalan. Nyalakan DND."
- [ ] Setelah aplikasi ditutup, `%APPDATA%\Pungkas` berisi `settings.json`
      (dan `history.json` kalau sudah ada tugas selesai), tanpa
      `dnd-recovery.json`.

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
- [ ] Buka Pengaturan: bagian **Data** menyebut jumlah sesi yang benar.
      **Hapus riwayat** berubah menjadi **Yakin hapus?**; setelah tekan kedua,
      riwayat dan penanda kalender kosong, tetapi papan, timer yang berjalan,
      dan pengaturan tidak berubah.
- [ ] Setelah menghapus riwayat, tutup lalu buka aplikasi: riwayat tetap kosong
      dan tidak ada entri yang muncul kembali.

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
- [ ] Tombol latar menampilkan pratinjau (kisi titik atau lengkung) dan mengganti
      latar Meja Kertas dan Lengkung Fokus. Keduanya punya versi terang dan
      gelap.
- [ ] Empat kotak prioritas tetap berbeda warna dan terbaca di kedua tema.
- [ ] Tema gelap + **Lengkung Fokus**: pita lebar, garis tipis, dan bloom sudut
      terlihat jelas, bukan hanya bayangan samar di belakang papan.
- [ ] Titik-titik 34 px adalah tekstur kertas yang sengaja ada di semua tema;
      titik itu tidak menandai data atau status apa pun.
- [ ] Tombol × di papan, Pengaturan, Riwayat, dan Bantuan punya ukuran, warna,
      dan hover yang sama. Mengarahkan kursor ke × tidak menggeser atau
      menggetarkan modal.
- [ ] Seret satu baris: salinan yang menempel di kursor menaruh judul tugas rata
      kiri, sejajar dengan kolom tugas di baris asli, bukan di tengah.
- [ ] Saat banner DND menampilkan **Buka pengaturan**, arahkan kursor ke tombol:
      latar menjadi tinta dan teks tetap terbaca, tidak menjadi tinta di atas
      tinta.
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

### 4.8 Pembaruan dari GitHub

Rilis uji harus publik dan memakai tag yang lebih baru dari build yang diuji.
Jangan menguji
dengan repo privat: pemeriksaan tanpa login memang akan gagal.

- [ ] Buka Pengaturan saat online: bagian **Pembaruan** memeriksa sebentar,
      lalu menampilkan "Sudah versi terbaru (0.1.2)." bila rilis uji belum ada.
- [ ] Cabut jaringan, buka ulang aplikasi: bagian pembaruan menampilkan catatan
      gagal; papan, timer, riwayat, dan DND tetap berjalan.
- [ ] Publikasikan rilis uji (misalnya `v0.1.3`) berisi ZIP x64/x86 dan
      `SHA256SUMS.txt`. Buka ulang Pengaturan: "Versi 0.1.3 tersedia." dan tombol
      **Unduh dan pasang**.
- [ ] Di build x64, unduhan memakai ZIP x64; di build x86, ZIP x86. Ukuran dan
      nama aset bisa dicek di `%APPDATA%\Pungkas\update\` selama unduhan.
- [ ] Setelah selesai: "Siap dipasang. Mulai ulang untuk memperbarui."
- [ ] Klik **Mulai ulang**. Tidak ada jendela helper yang muncul; aplikasi baru
      terbuka dengan versi 0.1.3 dan data papan/riwayat tetap ada.
- [ ] Unduhan mengikuti pengalihan GitHub ke
      `release-assets.githubusercontent.com`; tidak ada catatan
      "redirect without a Location header".
- [ ] Setelah restart, folder `update` bersih dan tidak ada
      `pungkas-old-*.exe` yang tertinggal. Salinan lama yang sempat tertinggal
      terhapus saat Pungkas dibuka lagi.
- [ ] Sebelum mengunduh, **Bersihkan cache** di bagian **Data** menghapus
      `update\`, `storage.log*`, dan `dnd.log*`, lalu menampilkan
      "Cache dibersihkan."; `settings.json`, `board.json`, `history.json`, dan
      `dnd-recovery.json` tetap ada.
- [ ] Saat unduhan berjalan atau **Mulai ulang** sudah tersedia, tombol cache
      redup dan catatan "Cache dipakai pembaruan yang belum selesai." muncul;
      berkas staging tidak hilang sebelum restart.
- [ ] Rusak checksum (unggah ZIP berbeda atau ubah `SHA256SUMS.txt`): unduhan
      ditolak, aplikasi lama tetap jalan, catatan gagal muncul.
- [ ] Rilis uji yang hanya berisi ZIP bernama versi lama (misalnya tag `v0.1.3`
      tetapi aset `Pungkas-0.1.2-windows-x64.zip`) tidak menawarkan unduhan.
- [ ] Tutup aplikasi setelah unduhan selesai, lalu buka lagi: tombol
      **Mulai ulang** masih tersedia tanpa mengunduh ulang.
- [ ] `pungkas.exe` dijalankan dari folder read-only: pembaruan gagal dengan
      catatan, aplikasi lama tetap bisa dibuka.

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
Startup        : lulus / gagal (nilai Run, login otomatis)
Otomatis 4.2   : lulus / gagal (....)
Manual 4.3     : lulus / gagal (....)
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
