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
| G. Registry toast/CloudStore | **Ditolak** | Bukan DND, butuh restart layanan, berisiko menyembunyikan notifikasi penting. |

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
