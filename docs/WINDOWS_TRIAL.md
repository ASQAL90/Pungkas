# Uji Windows: serah terima untuk agen

Dokumen ini untuk siapa pun, manusia atau agen, yang menjalankan Pungkas di PC
Windows. Tujuannya satu: membuktikan build ini jalan, ikonnya benar, dan jalur
DND otomatis hanya mengubah pengaturan saat diminta.

## 1. Prasyarat

- Windows 10 22H2 atau Windows 11.
- Rust stable dengan target MSVC:

  ```powershell
  rustup default stable
  rustup target add x86_64-pc-windows-msvc
  ```

- Visual Studio Build Tools dengan "Desktop development with C++". `link.exe`
  dan `rc.exe` harus ada di PATH.

## 2. Build dan unit test

Dari akar repo:

```powershell
.\scripts\build-windows.ps1
```

Itu menjalankan `cargo test --workspace`, lalu `cargo build --release -p pungkas-app`.

Hasil yang diharapkan:

| Crate | Test | Jumlah |
|-------|------|-------:|
| `pungkas-core` | domain, timer, DND policy | 47 |
| `pungkas-ui` | widget, tema, bantuan, riwayat, salinan ID/EN | 28 |
| `pungkas-app` | alur review, undo, DND, dan storage | 22 |

Semua harus lulus. Kalau ada yang gagal, berhenti dan laporkan, jangan lanjut ke
uji manual.

Artefak: `target\release\pungkas.exe`.

```powershell
(Get-Item .\target\release\pungkas.exe).VersionInfo |
  Select-Object FileVersion, ProductName, FileDescription
```

Harapan: `FileVersion 0.1.0`, `ProductName Pungkas`,
`FileDescription Pungkas focus board`.

## 3. Cek DND tanpa UI

Dua flag ini tidak membuka jendela. Keduanya keluar dengan kode 0 kalau berhasil.

```powershell
# Baca profil sekarang. Mencetak salah satu dari tiga nama profil.
.\target\release\pungkas.exe --dnd-check

# Nyalakan DND, baca ulang, pulihkan, tulis laporan.
.\target\release\pungkas.exe --dnd-cycle
Get-Content "$env:APPDATA\Pungkas\dnd-check.json"
```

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

Semua langkah memakai `pungkas.exe` yang sama. Reset dulu kalau perlu:

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\Pungkas" -ErrorAction SilentlyContinue
```

### 4.1 Ikon

- [ ] Explorer: `pungkas.exe` menampilkan ikon Pungkas yang dipilih, bukan ikon
      bawaan Rust.
- [ ] Taskbar saat aplikasi berjalan: ikon yang sama.
- [ ] Alt + Tab: ikon yang sama.
- [ ] Title bar tidak muncul (jendela tanpa dekorasi), tapi ikon taskbar tetap
      ada.
- [ ] `assets\icon\icon-16.png` masih terbaca sebagai bentuk yang sama, tidak
      jadi kotak warna acak.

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

## 5. Yang dikirim balik

Isi ini, lalu kirim apa adanya:

```text
Windows        : 10 / 11, build ....
Rust           : ....
Unit test      : lulus / gagal (sebutkan yang gagal)
--dnd-check    : ....
--dnd-cycle    : .... (tempel isi dnd-check.json)
Ikon           : lulus / gagal (sebutkan tempat yang gagal)
Manual 4.2     : lulus / gagal (....)
Otomatis 4.3   : lulus / gagal (....)
Kasus tepi 4.4 : lulus / gagal (....)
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
