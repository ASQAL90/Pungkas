# Windows Focus, DND, dan deteksi game

Catatan riset untuk menjawab satu pertanyaan: bisakah Pungkas membuat Windows
menganggapnya sedang bermain game, atau masuk ke **Settings > System > Focus**?

Ringkasnya: **tidak ada API publik untuk mengaku sebagai game.** Deteksi game
adalah heuristik milik Windows. Jalur resmi ke Focus adalah
`Windows.UI.Shell.FocusSessionManager`, tetapi memulai sesi Focus termasuk
Limited Access Feature yang butuh token dari Microsoft.

## 1. Bagaimana Windows menganggap app sedang bermain game

Windows tidak punya flag `IsGame = true` yang bisa diset aplikasi. DND otomatis
memakai beberapa sinyal:

1. **Daftar game Xbox Game Bar.** Game Bar menyimpan game yang dikenali di
   `HKCU\System\GameConfigStore\Children`. Nilai pentingnya `MatchedExeFullPath`.
   Daftar ini diisi Windows dari daftar yang Microsoft sediakan, bukan dari API
   yang bisa didaftari aplikasi sendiri. Sebagian entri bahkan tidak punya
   `MatchedExeFullPath` dan bukan game yang terpasang.
2. **Status fullscreen / Direct3D.** `SHQueryUserNotificationState` melaporkan
   keadaan seperti `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_BUSY`, dan
   `QUNS_PRESENTATION_MODE`. Ini pembacaan keadaan, bukan perintah. Tidak ada
   pasangan `SetQueryUserNotificationState`.
3. **Game Mode dan Game Bar.** Game Mode memakai sinyal fullscreen/D3D dan
   daftar game di atas. Hasilnya heuristik: game borderless, emulator, launcher,
   dan aplikasi fullscreen biasa bisa tidak terdeteksi atau salah deteksi.
4. **Game Bar Presence Writer.** Ini komponen resmi untuk status presence Xbox
   Live, bukan untuk DND. Memasang implementasi sendiri butuh COM server
   out-of-proc dan nilai `HKLM\SOFTWARE\Microsoft\WindowsRuntime\Server\...`.
   Itu juga tidak menyalakan DND.

`QUNS_QUIET_TIME` bukan DND. Itu quiet time bawaan Windows untuk jam pertama
setelah login/upgrade, bukan Focus Assist.

Kesimpulan: DND "When playing a game" bergantung pada daftar dan heuristik
Windows. Pungkas tidak bisa masuk daftar itu lewat API resmi.

## 2. Jalur resmi ke Settings > System > Focus

Windows 11 22H2+ menyediakan `Windows.UI.Shell.FocusSessionManager`.

Yang **boleh** dipakai tanpa izin khusus:

- `FocusSessionManager.IsSupported`
- `FocusSessionManager.GetDefault()`
- `FocusSessionManager.IsFocusActive`
- event `IsFocusActiveChanged`

Yang **termasuk Limited Access Feature (LAF)**:

- `TryStartFocusSession()`
- `TryStartFocusSession(DateTime)`
- `DeactivateFocus()`
- `FocusSession.End()`

LAF artinya aplikasi harus punya feature ID, token, dan attestation dari
Microsoft. Token diminta lewat LAF Access Token Request Form. Tanpa token,
panggilan untuk memulai/mengakhiri sesi tidak boleh diandalkan.

Focus session juga berbeda dari DND:

- Focus session menyalakan DND, mematikan badge/flashing taskbar, dan
  menampilkan timer.
- DND bisa menyala sendiri tanpa Focus session.
- Kalau DND sudah menyala sebelum sesi, DND tetap menyala setelah sesi selesai.

## 3. Pilihan untuk Pungkas

| Strategi | Status | Catatan |
|----------|--------|---------|
| A. Pengingat manual + tombol Settings | **Dipakai** | Selalu jalan. Tidak menulis registry. |
| B. `QuietHoursSettings` COM | Eksperimental | Tidak resmi, per-user, tanpa admin. Harus diuji di Windows 10/11 sebelum aktif. |
| C. `FocusSessionManager` + LAF | Masa depan | Jalur resmi, tetapi butuh persetujuan dan token Microsoft. |
| D. Mengaku sebagai game | **Ditolak** | Tidak ada API. Menulis `GameConfigStore` atau memalsukan fullscreen itu rapuh dan menyesatkan. |
| E. Fullscreen palsu saat timer jalan | **Ditolak** | Merusak desain widget 420x640 dan merebut layar pengguna. |
| F. `SendInput` Win+N | **Ditolak** | Merebut fokus, bergantung layout, mudah patah. |
| G. Registry CloudStore + restart layanan | **Ditolak** | Terbukti bisa menyalakan DND (lihat `taskbar-focus`), tetapi tidak resmi, me-restart layanan notifikasi, dan indikator shell tidak ikut berubah. |

## 4. Rekomendasi

1. Tetap pakai strategi A sebagai default dan fallback.
2. Jangan membuat Pungkas berpura-pura menjadi game. Itu bukan jalur yang stabil,
   dan hasilnya tetap bergantung pada setting pengguna.
3. Kalau otomatisasi ingin dikejar, urutannya:
   - minta token LAF untuk `FocusSessionManager`, lalu implementasi strategi C;
   - sambil menunggu, uji strategi B di Windows 10 dan 11 sebagai opt-in;
   - jangan pernah menulis `GameConfigStore` atau memakai trik fullscreen.
4. Deteksi Focus read-only boleh dipakai nanti untuk menghindari banner ganda:
   kalau `IsFocusActive == true`, Windows sudah menyalakan DND, jadi banner
   manual tidak perlu muncul. Ini tidak butuh LAF.
5. Tombol Settings tetap membuka `ms-settings:quiethours` (halaman Focus/Focus
   assist). Tooltip tetap menyebut Win + N (Windows 11) dan Win + A (Windows 10).

## 5. Rencana uji di Windows asli

- [ ] Windows 11: tombol Settings membuka **System > Focus** atau **Focus assist**.
- [ ] Windows 11: dengan aturan "When using an app in full-screen mode", aplikasi
      fullscreen memicu DND; Pungkas dalam ukuran widget tidak memicu DND.
- [ ] Windows 11: aturan "When playing a game" tidak diharapkan aktif hanya karena
      Pungkas berjalan. Ini memang batas Windows, bukan bug Pungkas.
- [ ] Windows 11: `IsFocusActive` terbaca benar saat sesi Focus dimulai/diakhiri.
- [ ] (Masa depan C) Dengan token LAF: `TryStartFocusSession` berhasil, timer
      Pungkas dan timer Focus sinkron, lalu `End()`/`DeactivateFocus` memulihkan
      keadaan.
- [ ] (Eksperimental B) Profil DND asli dipulihkan setelah selesai, jeda, ✓,
      keluar, dan crash.

## 6. Cara proyek lain menanganinya

Empat proyek dibaca langsung dari sumbernya. Hasilnya terbelah dua: yang
membiarkan DND, dan yang menembus API tidak resmi.

### super-productivity — tidak menyentuh DND

- Electron/TypeScript. Tidak ada registry, COM, atau WNF.
- `src/app/ui/tree-dnd` itu drag-and-drop pohon tugas, bukan Do Not Disturb.
  Namanya menyesatkan kalau hanya melihat daftar folder.
- Di Windows aplikasi hanya mem-flash taskbar dan mengisi progress bar saat sesi
  selesai, plus opsi menaikkan jendela. Power monitor dipakai untuk suspend/lock.
- Pelajaran: aplikasi besar pun akhirnya menyerahkan DND ke Windows.

### taskbar-focus (Rust, MIT) — CloudStore, restart layanan, lalu WNF

- Satu-satunya yang berbahasa Rust, dan yang paling dekat dengan jalur yang
  ditolak di `DECISIONS.md`.
- `src/os/dnd/cloudstore.rs`: cari container
  `...CloudStore\Store\DefaultAccount\Current\*quiethourssettings`, lalu tulis
  ulang nama profil di dalam blob biner. Path ditemukan, bukan di-hardcode,
  karena nama leaf berganti:
  - Windows 10: `$windows.data.notifications.quiethourssettings`
  - Windows 11 22H2+: `$windows.data.donotdisturb.quiethourssettings`
  Semua container (default dan per-akun GUID) harus ditulis agar tidak
  bertentangan.
- `src/os/dnd/service.rs`: restart `WpnUserService_*`. Tanpa ini perubahan tidak
  terlihat, karena layanan menyimpan state di memori. Nama layanan berakhiran
  per-logon, jadi dienumerasi lewat `EnumServicesStatusExW`, bukan ditebak.
- `src/os/dnd/wnf.rs`: verifikasi state efektif lewat `NtQueryWnfStateData` dan
  `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED` (`0x0D83063EA3BF1C75`).
  `0` off, `1` PriorityOnly, `2` AlarmsOnly.
- Repo itu menulis batasnya sendiri: indikator di taskbar dan toggle Settings
  tidak ikut berubah karena Explorer meng-cache state. Penegakan tetap jalan
  karena layanan notifikasi di-restart.
- Artinya jalur G memang bisa dibuat, tetapi mahal dan rapuh. Tetap ditolak.

### focus-time-app (Python + helper C++) — COM `QuietHoursSettings`

- Mengirim `windows-dnd.exe`, dibangun dari `windows-dnd-msvc/`. IDL-nya
  berdasarkan gist Rafael Rivera (MIT).
- Inti helper: `CoCreateInstance(CLSID_QuietHoursSettings)`,
  `CLSCTX_LOCAL_SERVER`, lalu `IQuietHoursSettings::get_UserSelectedProfile`
  atau `put_UserSelectedProfile`.
  CLSID `{f53321fa-34f8-4b7f-b9a3-361877cb94cf}`, IID
  `{6bff4732-81ec-4ffb-ae67-b6c1bc29631f}`.
- Profil yang dipakai: `Microsoft.QuietHoursProfile.Unrestricted`,
  `.PriorityOnly`, dan `.AlarmsOnly`. `PriorityOnly` adalah toggle "Do not
  disturb" di Windows 11.
- CLI helper: `get-profile`, `set-priority-only`, `set-alarms-only`, `set-off`.
  Sisi Python memanggilnya lewat `subprocess`, melacak `is_dnd_active`, dan
  memulihkan saat `stop`.
- Ini persis strategi B, dipakai di produksi.

### LoudToast (PowerShell + C# 5) — COM yang sama, plus per-app

- Mendeklarasikan ulang COM `QuietHours.dll` (di-host `WpnUserService`) langsung
  di C#. CLSID dan IID sama dengan focus-time-app.
- Selain `UserSelectedProfile`, ia membaca `ActiveProfile` (gabungan pilihan
  pengguna dan aturan otomatis) dan `ActiveQuietMomentProfile`, serta bisa
  memanggil `TurnOffCurrentlyActiveQuietMoment`.
- Untuk notifikasi sendiri, ia memakai `NotificationController.dll`
  (CLSID `{d18705be-fc2f-44c8-aeff-1cd49aea8fc1}`) untuk membaca dan menulis
  setelan per-app: banner, action center, urgent.
- Pola "tembus DND": kalau banner akan disembunyikan, DND dimatikan selama
  banner tampil, lalu dipulihkan proses latar tersembunyi.
- Catatan penulisnya: interface direkonstruksi dari proxy/stub dan PDB build
  26200. Itu bukti jalur ini bisa berubah antar-build.

### Konsekuensi untuk Pungkas

- Strategi A tetap default. Tidak ada alasan mengubahnya.
- Strategi B sekarang punya dua implementasi independen dengan CLSID dan nama
  profil yang sama. Risiko "interface-nya tidak ada" turun. Risiko "berubah
  antar-build" tetap.
- Kalau B dikerjakan, tiru kontrak focus-time-app: baca profil pengguna dulu,
  ubah hanya kalau perlu, pulihkan hanya kalau Pungkas yang mengubah, lalu baca
  ulang untuk verifikasi. Kalau gagal, tampilkan status, jangan diam.
- Jangan tulis CloudStore dan jangan restart `WpnUserService`. Manfaatnya kecil
  dibanding risiko mematikan layanan notifikasi pengguna.

## Referensi

- [Notifications and Do Not Disturb in Windows](https://support.microsoft.com/en-us/windows/experience/notifications-and-do-not-disturb-in-windows)
- [Focus: stay on task without distractions](https://support.microsoft.com/en-us/windows/focus-stay-on-task-without-distractions-in-windows-cbcc9ddb-8164-43fa-8919-b9a2af072382)
- [FocusSessionManager class](https://learn.microsoft.com/en-us/uwp/api/windows.ui.shell.focussessionmanager)
- [Detect and react to focus session state](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/applifecycle/focus-session)
- [LimitedAccessFeatures class](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.limitedaccessfeatures)
- [SHQueryUserNotificationState](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate)
- [QUERY_USER_NOTIFICATION_STATE](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-query_user_notification_state)
- [Game Bar Presence Writer](https://learn.microsoft.com/en-us/windows/win32/devnotes/gamebar-presencewriter)
- [Launch Windows Settings](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings-app)
- [super-productivity](https://github.com/johannesjo/super-productivity)
- [taskbar-focus](https://github.com/yoelrosenthal/taskbar-focus) — CloudStore + restart `WpnUserService` + WNF
- [focus-time-app](https://github.com/focus-time/focus-time-app) — helper C++ `QuietHoursSettings`
- [LoudToast](https://github.com/dooblpls/LoudToast) — COM `QuietHoursSettings` dan setelan per-app
- [gist Rafael Rivera: QuietHours IDL](https://gist.github.com/riverar/085d98ffb1343e92225a10817109b2e3)
