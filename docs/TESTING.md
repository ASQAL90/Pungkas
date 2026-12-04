# Testing

## Perintah

Semua perintah dijalankan dari root repo.

```sh
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p pungkas-app --release
```

`cargo build -p pungkas-app` hanya menghasilkan aplikasi di Windows. Di Linux,
crate itu menjadi stub yang mencetak pesan.

### Di Termux

`/storage/emulated/0` tidak bisa mengeksekusi build script. Arahkan target ke
home:

```sh
CARGO_TARGET_DIR=$HOME/.cache/pungkas-target cargo test --workspace
CARGO_TARGET_DIR=$HOME/.cache/pungkas-target cargo clippy --workspace --all-targets -- -D warnings
```

Build silang Windows memakai LLVM mingw dan `-Z build-std`:

```sh
# x64
RUSTC_BOOTSTRAP=1 \
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$HOME/.cache/mingw-shim/cc.sh \
CARGO_TARGET_DIR=$HOME/.cache/winprobe/target \
cargo build --release -p pungkas-app --target x86_64-pc-windows-gnu \
  -Z build-std=std,panic_unwind

# x86
RUSTC_BOOTSTRAP=1 \
CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER=$HOME/.cache/mingw32-shim/cc.sh \
CARGO_TARGET_DIR=$HOME/.cache/winprobe/target \
cargo build --release -p pungkas-app --target i686-pc-windows-gnu \
  -Z build-std=std,panic_unwind
```

Kedua build diverifikasi sebagai PE32+ x64 dan PE32 i386, subsistem GUI, dengan
ikon, group icon, dan VERSION di `.rsrc`.

## Yang sudah ditest otomatis

| Area | Tes |
|------|-----|
| Timer | mulai, jeda, lanjut, reset, selesai sekali, lompatan sleep, hitung waktu fokus |
| Papan | 8 slot, kategori dari posisi, batas 60 karakter, durasi valid, satu timer, deteksi pindah timer, swap, `move_to` yang menggeser slot dan mengikuti timer, `normalize` saat data lama dimuat, selesai + kosongkan slot, judul kosong/spasi tidak bisa mulai atau selesai, `board.json` round-trip |
| Riwayat | batas 5000, urutan terbaru dulu, filter tanggal, 10 entri per halaman, salin teks satu baris per tugas, CSV ber-BOM dengan escaping dan netralisasi formula, judul tanpa karakter kontrol, normalisasi saat dimuat, revisi cache, pengosongan yang tetap menaikkan revisi, panel dan toast undo, undo menghapus entri terbaru dan mengembalikan tugas, jendela 5 detik |
| Penyimpanan | file hilang jatuh ke default, round-trip settings/board/history/recovery, JSON rusak di-kuarantina sebagai `.corrupt-<stamp>`, file melebihi batas ditolak sebelum dibaca, history dinormalisasi, penulisan atomik tanpa `.tmp` tersisa, bersihkan cache hanya menghapus log/staging/tmp dan mempertahankan state |
| Selesai & istirahat | popup setelah timer habis, konfirmasi dua langkah, konfirmasi ✓ langsung, jeda timer saat dialog dan lanjut saat batal, istirahat 10 menit, tawaran 20/30 menit setelah dua sesi gagal, reset per hari/judul, lanjut tugas, batal saat mulai tugas lain, hapus riwayat membuang entri dan undo |
| Pindah timer | minta konfirmasi, timer lama tetap jalan sampai dikonfirmasi, batal tidak mengubah apa pun, timer habis membatalkan permintaan |
| Pengaturan | default, round-trip JSON, `close_to_tray` dan `start_with_windows` untuk settings lama, field lama yang tidak dipakai diabaikan, versi yang diabaikan tersimpan eksplisit, tombol Data mengonfirmasi hapus riwayat dan menjelaskan cache yang ditahan |
| Startup | default menyala, pilihan tersimpan, perintah Run mengutip path berspasi, catatan gagal tampil |
| Pembaruan | versi selalu tampil, transisi versi, centang otomatis, versi diabaikan, catatan rilis terbatas, aset harus cocok versi dan arsitektur, checksum harus 64 digit hex, allowlist host/HTTPS/redirect, staging per arsitektur, ekstraksi exe tanpa menulis seluruh ZIP, versi staging lama tidak ditawarkan, kegagalan pemasangan exe dilaporkan dengan alasan singkat dan build lama dipulihkan |
| Jendela | header kolom, 8 tombol ▶/❚❚ dan 8 tombol ✓ dengan label Mulai/Selesai, tombol redup saat judul kosong, modal pengaturan, label Finish di EN |
| DND | default otomatis; manual tidak mengubah setting; fake controller enable/restore sekali dan membaca status; gagal enable jatuh ke manual; enable yang gagal tetapi mungkin sudah menulis tetap menyimpan pemulihan; gagal restore bisa diulang; banner gagal menyebut Buka Pengaturan |
| Instance | hanya satu jendela; peluncuran kedua memberi sinyal dan keluar |
| i18n | toggle ID/EN, akronim PUNGKAS lengkap di dua bahasa |
| Render | `egui_kittest` memastikan merek, Q1–Q4, banner DND, tombol pengaturan, popup selesai, dialog konfirmasi ✓, peringatan pindah timer, tombol konfirmasi kedua, tawaran istirahat, panel riwayat dengan filter dan halaman, toast undo, versi dan centang pembaruan, kontak Kredit, serta bagian Data tergambar; banner DND dan istirahat tetap satu baris dan baris ke-8 muat di 420×640; teks tombol banner kontras di semua keadaan; tutup memakai chip 24 px yang sama di header dan modal dan ukurannya tidak berubah saat hover; judul bulan kalender berada di tengah antara panah; salinan baris judul pendek tetap menaruh tombol selesai di tepi kanan; tombol “Yakin hapus?” berubah isi saat hover; kotak centang memakai kursor tangan |

## Gate per milestone

Setiap milestone harus lolos, berurutan:

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. Build Windows di CI (`windows-latest`)
5. Checklist manual di Windows 10 dan 11 untuk milestone yang menyentuh jendela

Jangan lanjut milestone kalau salah satu gagal.

## Checklist manual Windows

Belum dijalankan. Centang setelah aplikasi nyata bisa dibuka.

### Papan dan timer

- [ ] 8 baris, 4 kotak, warna dan label sesuai.
- [ ] Judul >60 karakter terpotong, bukan error.
- [ ] Durasi hanya 30–120 kelipatan 15; select terkunci saat Running.
- [ ] Hanya satu timer berjalan; mulai slot lain memunculkan peringatan.
- [ ] Peringatan pindah menampilkan judul tugas lama dan tugas baru.
- [ ] "Tetap di sini" menutup peringatan; timer lama tetap jalan tanpa jeda.
- [ ] "Pindah" memulai timer baru dan timer lama berhenti.
- [ ] Peringatan terbuka saat timer lama habis: peringatan hilang, popup selesai
      yang muncul.
- [ ] Sleep 10 menit saat timer jalan; setelah bangun sisa waktu benar.
- [ ] Timer selesai: baris "Selesai" merah dan menonjol, tidak auto-hapus.
- [ ] Timer habis membuka popup "Tugas ... sudah selesai?".
- [ ] Tekanan pertama pada "Sudah selesai" hanya mengubah warna tombol dan
      menampilkan petunjuk; tugas masih ada.
- [ ] Tekanan kedua mengakhiri tugas, mencatat riwayat, lalu mengosongkan slot.
- [ ] "Nanti" menutup popup; ✓ pada baris yang sudah habis membuka popup lagi.
- [ ] "Belum selesai" menawarkan istirahat 10 menit.
- [ ] Istirahat tampil sebagai banner, hitung mundur benar, dan "Lewati" menutupnya.
- [ ] Setelah istirahat, "Lanjut tugas" memulai tugas yang sama dari durasi penuh.
- [ ] Memulai tugas lain saat istirahat membatalkan istirahat.
- [ ] Dua timer habis untuk tugas yang sama di hari yang sama menawarkan 20 atau
      30 menit; ganti hari atau ganti judul mengembalikan tawaran 10 menit.
- [ ] ✓ pada tugas idle/berjalan membuka dialog konfirmasi; "Batal" mengembalikan
      timer yang tadi berjalan, "Ya, selesaikan" mencatat riwayat.
- [ ] ✓ mengosongkan slot; bilah undo selebar jendela punya bilah kemajuan yang
      bergerak mulus dan tetap menampilkan tombol Batalkan meski judul panjang.
- [ ] Bilah undo naik halus saat muncul, lalu habis tepat setelah 5 detik.
- [ ] Undo 5 detik mengembalikan tugas dan menghapus entri riwayat terbaru.
- [ ] Riwayat menyimpan waktu lokal dan bertahan setelah restart.
- [ ] Tutup aplikasi dengan papan terisi, buka lagi: semua judul, durasi, dan
      sisa timer kembali.
- [ ] Riwayat: filter kalender, 10 entri per halaman, Salin dan Ekspor CSV
      mengikuti filter di semua halaman; dialog Simpan sebagai bawaan Windows
      muncul dan file CSV terbuka rapi di Excel.
- [ ] Kalender: panah bulan tidak menutup popup, judul bulan dan tahun tepat di
      tengah antara kedua panah, hari bertitik menandai tanggal berisi riwayat,
      Sabtu/Minggu memakai aksen, hari ini ber-outline, dan tanggal terpilih
      terisi.
- [ ] Salin menghasilkan satu baris per tugas dengan menit rencana dan menit
      fokus; labelnya mengikuti bahasa aktif.
- [ ] Seret titik kiri baris memindahkan tugas; salinan baris menempel di kursor,
      baris asal meredup, garis tujuan terlihat, baris lain bergeser, dan timer
      yang aktif ikut pindah. Menyeret judul tidak memindahkan baris dan tidak
      menyeleksi teks.
- [ ] Salinan baris tetap utuh untuk judul pendek: durasi timer dan tombol
      prioritas menempel di tepi kanan, tidak berkumpul di dekat judul.
- [ ] Kursor berubah jadi tangan saat menunjuk timer/prioritas/selesai, jadi
      teks di kolom judul, cakar saat menyeret, dan dilarang di tombol redup.
- [ ] Kursor juga jadi tangan di tombol dan kotak centang Riwayat, Bantuan,
      Filosofi, Kredit, dan Pengaturan.
- [ ] Tab Kredit: email dan LinkedIn bisa diklik, versi aplikasi terlihat.

### Jendela

- [ ] Jendela biasa yang bisa difokuskan, tidak pernah topmost, tanpa title bar
      bawaan.
- [ ] Ikon Pungkas tampil di header; nama, tagline, dan titik seret memindahkan
      jendela.
- [ ] Jendela tidak bisa di-resize.
- [ ] Header kolom Tugas, Timer, Prio, Status lurus dengan isi baris.
- [ ] Delapan slot tampil; kalau jendela dipendekkan, papan bisa di-scroll.
- [ ] Tombol kanan baris berupa ✓ bulat; tooltip dan label aksesibilitasnya
      Selesai (ID) / Finish (EN), bukan OK.
- [ ] Tombol timer berupa ▶ saat berhenti dan ❚❚ saat berjalan; tooltip-nya
      Mulai/Jeda (ID) atau Start/Pause (EN).
- [ ] Saat pointer melewati baris, veil baris sedikit lebih terang; baris yang
      timernya jalan tetap bergaris aksen.
- [ ] Lebar 420×640 terlihat seperti mock: padding 10 px, title bar 40 px,
      header kolom kapital, dan jarak kotak 7 px.
- [ ] Klik ×: jendela hilang dari taskbar dan Alt+Tab, ikon tray tetap ada.
- [ ] Klik kiri tray membuka jendela; klik kanan membuka menu Buka/Keluar.
- [ ] Matikan "Tutup jendela ke tray", lalu × dan Alt+F4 keluar.
- [ ] Pengaturan default: "Jalankan saat Windows menyala" tercentang.
- [ ] Di `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ada nilai
      `Pungkas` berisi path exe yang dikutip. Nilai milik program lain tidak
      berubah.
- [ ] Hapus centang opsi itu: nilai `Pungkas` hilang, nilai lain tetap ada.
- [ ] Login Windows atau restart: Pungkas terbuka otomatis. Peluncuran kedua
      saat aplikasi sudah jalan tetap tidak membuat jendela baru.
- [ ] Kalau registry menolak perubahan, catatan singkat muncul di Pengaturan dan
      centang kembali ke pilihan sebelumnya.
- [ ] Bagian **Data** menampilkan jumlah sesi. **Hapus riwayat** berubah jadi
      **Yakin hapus?**; saat disorot, tombol konfirmasi itu berubah warna
      dengan jelas. Tekanan kedua mengosongkan riwayat dan penanda kalender,
      tetapi papan dan timer yang sedang jalan tidak berubah.
- [ ] **Bersihkan cache** menghapus `update\`, `storage.log*`, dan `dnd.log*`,
      lalu menampilkan "Cache dibersihkan."; `settings.json`, `board.json`,
      `history.json`, dan `dnd-recovery.json` tetap ada.
- [ ] Saat unduhan berjalan atau pembaruan sudah siap dipasang, tombol cache
      redup dan catatan "Cache dipakai pembaruan yang belum selesai." muncul;
      file staging tidak hilang.
- [ ] Pindah monitor dan ubah DPI 100/125/150%: skala tetap wajar.
- [ ] Restart: isi papan dan pengaturan kembali.
- [ ] Klik dua kali aplikasi atau jalankan `pungkas.exe` lagi: tidak ada jendela
      kedua, jendela pertama kembali ke depan.
- [ ] Saat jendela disembunyikan ke tray, peluncuran kedua memunculkannya lagi.
- [ ] Hotkey `Ctrl+Alt+F` belum ada; jangan diuji sampai fitur itu masuk.

### DND

- [ ] Default **Otomatis** tercentang; banner muncul hanya saat timer fokus
      berjalan.
- [ ] Jika COM bekerja, banner menampilkan "DND aktif selama fokus." dan
      Windows benar-benar diam.
- [ ] Jika COM gagal, banner satu baris menampilkan "DND belum aktif." dengan
      tombol Buka pengaturan. Banner memakai tempat subjudul, jadi kedelapan
      baris papan tetap terlihat tanpa menggulir.
- [ ] Mematikan DND dari Windows saat timer berjalan: dalam ±30 detik banner
      berubah ke catatan gagal (interval sengaja jauh dari laju frame).
- [ ] Menghapus centang Otomatis: Pungkas berhenti menyentuh DND dan kembali ke
      pengingat manual.
- [ ] Banner hilang saat jeda, selesai, timer habis, dan istirahat.
- [ ] "Buka pengaturan" membuka halaman Focus Assist / DND di Settings.
- [ ] Windows 11: halaman yang terbuka adalah **System > Focus** (atau Focus
      assist di build lama).
- [ ] Aturan "When using an app in full-screen mode" memicu DND untuk aplikasi
      fullscreen. Pungkas sebagai widget 420x640 tidak memicunya; ini memang
      batas Windows, bukan bug.
- [ ] Pungkas tidak muncul sebagai game dan tidak menulis
      `HKCU\System\GameConfigStore`. Aturan "When playing a game" tidak
      diharapkan aktif hanya karena Pungkas berjalan.
- [ ] (Masa depan) `FocusSessionManager.IsFocusActive` terbaca benar tanpa LAF.
- [ ] (Masa depan C, butuh token LAF) `TryStartFocusSession` dan
      `DeactivateFocus` sinkron dengan timer Pungkas.
- [ ] Jalur DND tidak menulis registry atau `CloudStore`. Satu-satunya nilai
      registry Pungkas adalah `Pungkas` di Run untuk opsi startup.
- [ ] Windows 10: Win + A membuka Action Center. Windows 11: Win + N membuka
      Notification Center.
- [ ] (Eksperimental B) COM `QuietHoursSettings` diuji di Windows 10 22H2 dan
      Windows 11 22H2/23H2/24H2: efek langsung, tanpa restart.
- [ ] (Eksperimental B) Profil asli dipulihkan setelah selesai, jeda, ✓, keluar,
      dan crash.
- [ ] (Eksperimental B) Timer selesai saat DND aktif: toast "Fokus selesai" tetap
      muncul.
- [ ] (Eksperimental B) Pengguna yang sudah DND sebelum sesi tidak kehilangan
      DND-nya.

### Pembaruan

Uji ini butuh koneksi dan rilis publik di GitHub. Jangan jalankan saat repo masih
privat; pemeriksaan akan gagal dan itu benar.

- [ ] Saat mulai, pemeriksaan otomatis berjalan tanpa popup; ikon Pengaturan
      diberi titik bila ada rilis baru.
- [ ] Pengaturan selalu menampilkan "Versi saat ini 0.1.2"; saat ada rilis baru
      tampil "0.1.2 » 0.2.0".
- [ ] Membuka Pengaturan atau menekan **Periksa pembaruan** menampilkan popup
      berisi catatan rilis, **Perbarui sekarang**, **Nanti**, dan **Abaikan
      versi ini**.
- [ ] "Abaikan versi ini" menyimpan versi itu; pemeriksaan otomatis berikutnya
      tidak menandai versi yang sama, tetapi versi lebih baru tetap muncul dan
      pemeriksaan manual masih menampilkannya.
- [ ] Mematikan centang otomatis menghentikan jadwal 24 jam; menyalakannya lagi
      memeriksa sekarang.
- [ ] Tanpa jaringan, bagian pembaruan menampilkan catatan gagal; papan, timer,
      riwayat, dan DND tetap jalan. Tidak ada crash atau dialog yang memblokir.
- [ ] Rilis uji dengan tag lebih baru (misalnya `v0.1.3`) memunculkan
      "Versi 0.1.3 tersedia." dan tombol **Unduh dan pasang**.
- [ ] Build x64 memilih `Pungkas-0.1.3-windows-x64.zip`; build x86 memilih
      `-windows-x86.zip`.
- [ ] Unduhan aset dari `github.com/.../releases/download/...` mengikuti
      pengalihan 302 ke `release-assets.githubusercontent.com`; tidak muncul
      "redirect without a Location header".
- [ ] Unduhan selesai, checksum cocok, lalu muncul "Siap dipasang. Mulai ulang
      untuk memperbarui." dan tombol **Mulai ulang**.
- [ ] Klik **Mulai ulang**: jendela lama menutup, helper tidak menampilkan
      jendela, build baru terbuka, dan versi di Pengaturan berubah.
- [ ] Setelah restart, `%APPDATA%\Pungkas\update\<arch>\` bersih (atau hanya
      berisi `last-error.txt` bila gagal) dan tidak ada `pungkas-old-*.exe`
      yang tertinggal. Kalau helper sempat meninggalkan salinan, salinan itu
      terhapus saat Pungkas dibuka lagi.
- [ ] Kalau helper gagal (misalnya exe terkunci antivirus), build lama terbuka,
      staging yang gagal dibersihkan, dan Pengaturan menampilkan **Nggak bisa
      memasang pembaruan.** beserta alasan singkatnya sekali; tombol **Mulai
      ulang** tidak muncul lagi untuk staging itu.
- [ ] Staging x64 dan x86 terpisah: meninggalkan unduhan x64 tidak membuat build
      x86 menawarkan **Mulai ulang**.
- [ ] Data papan, riwayat, dan pengaturan tetap ada setelah pembaruan.
- [ ] Checksum yang salah, ZIP tanpa `pungkas.exe`, ZIP dengan nama versi lama,
      atau ZIP yang lebih besar dari batas ditolak; aplikasi lama tetap jalan
      dan hanya catatan gagal yang muncul.
- [ ] Menutup aplikasi setelah unduhan selesai, lalu membukanya lagi:
      Pengaturan menawarkan **Mulai ulang** tanpa mengunduh ulang.
- [ ] Menjalankan `pungkas.exe --apply-update 0` tanpa `pending.json` tidak
      membuka jendela dan tidak merusak exe; helper mencoba membuka aplikasi
      lagi.
- [ ] Rilis draft atau prerelease tidak ditawarkan (API `latest` tidak
      mengembalikannya).
- [ ] Rilis publik berisi dua ZIP dan `SHA256SUMS.txt`; isi checksum cocok
      dengan `Get-FileHash` di Windows.
- [ ] ZIP pengguna tidak memuat folder `brand/`; isinya hanya exe, README,
      LICENSE, dan THIRD_PARTY_NOTICES. `SHA256SUMS.txt` ada di akar rilis,
      bukan di dalam ZIP.

### Tema, latar, dan tombol

- [ ] Tema gelap + **Lengkung Fokus**: pita lebar, garis tipis, dan bloom sudut
      terlihat jelas di title bar, margin, dan celah kotak, bukan hanya di
      belakang papan.
- [ ] Titik-titik 34 px adalah tekstur kertas dan tetap halus di kedua tema;
      titik itu tidak menandai data atau status apa pun.
- [ ] Tema gelap + **Meja Kertas**: bloom sudut, seam, dan kisi titik masih
      terlihat tanpa membuat teks sulit dibaca.
- [ ] Tema terang tetap lembut; tidak ada pita yang menabrak teks.
- [ ] Tombol × di papan, Riwayat, Bantuan, dan Pengaturan memakai bentuk, warna,
      dan hover yang sama; mengarahkan kursor ke × tidak menggeser atau
      menggetarkan seluruh modal.
- [ ] Saat baris diseret, salinan yang menempel di kursor menaruh judul tugas
      rata kiri, sejajar dengan kolom tugas di baris asli.
- [ ] Teks **Buka pengaturan** di banner DND tetap terbaca saat hover, ketika
      latar tombol berubah menjadi tinta.
- [ ] Tombol di Riwayat, Bantuan, Pengaturan, dan dialog punya outline saat
      diam, veil saat hover, dan outline lebih kuat saat ditekan.
- [ ] Tombol utama (Perbarui sekarang, Unduh dan pasang, Mulai ulang, Ya
      selesaikan) terisi tinta dengan teks warna latar.
- [ ] Tab Bantuan/Filosofi/Kredit terlihat sebagai tombol tersegmentasi; tab
      aktif terisi tinta.

### Ketahanan

- [ ] `settings.json`, `board.json`, atau `history.json` rusak: file di-rename
      ke `<nama>.corrupt-<timestamp>`, aplikasi mulai dari default, tidak crash,
      dan alasan tercatat di `storage.log`.
- [ ] File state yang membengkak di atas batas (8 MiB) dipindahkan, bukan dibaca
      ke memori.
- [ ] Disk penuh atau file read-only: papan/riwayat lama tetap ada, aplikasi
      tidak crash, dan penyimpanan dicoba lagi setelah ±5 detik.
- [ ] `dnd.log` dan `storage.log` berhenti tumbuh di 256 KiB dan dirotasi.
- [ ] Timer jalan 24 jam: tidak ada kebocoran memori.
- [ ] Tanpa jaringan: semua fitur tetap jalan.
