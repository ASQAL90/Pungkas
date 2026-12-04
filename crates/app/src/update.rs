//! GitHub release updater.
//!
//! Pungkas publishes portable ZIPs on GitHub Releases. A check reads the
//! latest release, compares its tag with the running version, and downloads
//! the ZIP that matches this executable's architecture. The download is
//! verified with the SHA-256 digest GitHub publishes (or the release
//! `SHA256SUMS.txt` fallback), the `pungkas.exe` inside is staged, and a small
//! helper relaunches the app after the current process exits.
//!
//! Only the release check and the chosen download touch the network. No user
//! data is sent.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// `releases/latest` for the repository in `Cargo.toml`.
const API_LATEST: &str = "https://api.github.com/repos/ASQAL90/Pungkas/releases/latest";
/// Opened by "View all release notes". No API call is made.
pub const RELEASES_URL: &str = "https://github.com/ASQAL90/Pungkas/releases";
const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";
const STAGED_EXE: &str = "pungkas.exe";
const PENDING_FILE: &str = "pending.json";
const MAX_DOWNLOAD_BYTES: usize = 128 * 1024 * 1024;
const MAX_API_BYTES: usize = 4 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: usize = 1024 * 1024;
const MAX_PENDING_BYTES: u64 = 64 * 1024;
const MAX_EXE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 10_000;
const MAX_NOTES_CHARS: usize = 16_000;
const MAX_ASSETS: usize = 64;
/// How long the helper waits for the old process to release its executable.
const PARENT_WAIT_MS: u32 = 30_000;

/// A numeric dotted version. Tags may be written as `v1.2.3` or `1.2.3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let mut parts = text.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        if parts.any(|part| !part.is_empty()) {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_newer_than(self, other: Self) -> bool {
        self > other
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version {
        major: 0,
        minor: 0,
        patch: 0,
    })
}

/// One release asset from the GitHub API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// `sha256:<hex>` when GitHub supplies it.
    pub digest: Option<String>,
}

/// A published release that the updater may install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    /// The Markdown body GitHub shows as the release summary.
    pub notes: String,
    pub assets: Vec<Asset>,
}

/// Result delivered by the background check or download thread.
#[derive(Debug)]
pub enum UpdateEvent {
    Checked(Result<Option<Release>, String>),
    Downloaded(Result<Version, String>),
}

/// UI-facing state. The settings overlay renders this without knowing about
/// threads or GitHub.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Current(Version),
    Available(Release),
    Downloading(Version),
    Ready(Version),
    Failed(String),
    /// The helper could not start or finish swapping the executable.
    ApplyFailed(String),
}

#[derive(Debug, Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<RawAsset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Debug, Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Pending {
    version: String,
    sha256: String,
}

/// Parse the `releases/latest` response body. Drafts and prereleases are
/// rejected even though the API normally filters them out.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let raw: RawRelease = serde_json::from_str(json).map_err(|error| error.to_string())?;
    if raw.draft || raw.prerelease {
        return Err("release is not stable".to_owned());
    }
    if raw.assets.len() > MAX_ASSETS {
        return Err("release has too many assets".to_owned());
    }
    let version = Version::parse(&raw.tag_name).ok_or_else(|| "invalid release tag".to_owned())?;
    let assets = raw
        .assets
        .into_iter()
        .map(|asset| Asset {
            name: asset.name,
            url: asset.browser_download_url,
            size: asset.size,
            digest: asset.digest,
        })
        .collect();
    let notes = raw.body.trim().chars().take(MAX_NOTES_CHARS).collect();
    Ok(Release {
        tag: raw.tag_name,
        version,
        notes,
        assets,
    })
}

/// Architecture suffix used by the portable ZIP names.
pub fn target_suffix() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "windows-x86",
        _ => "windows-x64",
    }
}

/// Pick the ZIP for the running architecture. The name must carry the exact
/// release version, not just the architecture suffix.
pub fn pick_zip(release: &Release) -> Option<&Asset> {
    let expected = format!("Pungkas-{}-{}.zip", release.version, target_suffix());
    release.assets.iter().find(|asset| asset.name == expected)
}

/// Find one file hash in a `sha256sum`-style list.
pub fn checksum_for<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64).then_some(hash)
    })
}

/// Compare a downloaded file with a lower-case hex digest.
pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), String> {
    if expected.len() != 64 || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("checksum is not a SHA-256 hex digest".to_owned());
    }
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("checksum mismatch".to_owned())
    }
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Pull `pungkas.exe` out of the portable ZIP into the staging folder.
///
/// Only that one entry is read, so a tampered archive cannot scatter files
/// across the profile. The extracted file is written beside the destination
/// and renamed into place.
pub fn extract_exe(zip_path: &Path, destination: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("archive has too many entries".to_owned());
    }

    let mut index = None;
    for candidate in 0..archive.len() {
        let entry = archive
            .by_index(candidate)
            .map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        if name == STAGED_EXE || name.ends_with(&format!("/{STAGED_EXE}")) {
            index = Some(candidate);
            break;
        }
    }

    let index = index.ok_or_else(|| "archive does not contain pungkas.exe".to_owned())?;
    let entry = archive.by_index(index).map_err(|error| error.to_string())?;
    if entry.size() > MAX_EXE_BYTES {
        return Err("executable is too large".to_owned());
    }

    let temp = destination.with_extension("tmp");
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut output = fs::File::create(&temp).map_err(|error| error.to_string())?;
    // `entry.size()` is metadata supplied by the archive. Cap the actual copy
    // as well so a lying ZIP header cannot fill the disk.
    let copied = io::copy(&mut entry.take(MAX_EXE_BYTES + 1), &mut output)
        .map_err(|error| error.to_string())?;
    if copied > MAX_EXE_BYTES {
        drop(output);
        let _ = fs::remove_file(&temp);
        return Err("executable is larger than the limit".to_owned());
    }
    output.sync_all().map_err(|error| error.to_string())?;
    drop(output);
    fs::rename(&temp, destination).map_err(|error| error.to_string())
}

/// `%APPDATA%\Pungkas\update`, or a local fallback when APPDATA is absent.
pub fn update_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Pungkas")
        .join("update")
}

/// Downloads are kept per architecture, so an x86 build can never apply an
/// x64 executable that an earlier run happened to leave behind.
pub fn staging_dir() -> PathBuf {
    update_dir().join(target_suffix())
}

pub fn pending_path() -> PathBuf {
    staging_dir().join(PENDING_FILE)
}

pub fn staged_exe_path() -> PathBuf {
    staging_dir().join(STAGED_EXE)
}

/// True when a verified executable is waiting for a restart.
pub fn has_pending() -> bool {
    pending_path().is_file() && staged_exe_path().is_file()
}

/// Version recorded by a finished download, if one is still staged and newer
/// than the running build. A leftover record from a build that was already
/// installed (or a manually replaced executable) must not show "Restart".
pub fn staged_version() -> Option<Version> {
    if !has_pending() {
        return None;
    }
    let version = Version::parse(&read_pending().ok()?.version)?;
    version.is_newer_than(current_version()).then_some(version)
}

/// Start a check on a background thread. The receiver yields exactly one
/// event, so the UI can poll without blocking.
pub fn start_check() -> Receiver<UpdateEvent> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(UpdateEvent::Checked(check_latest()));
    });
    receiver
}

/// Download, verify, and stage the release on a background thread.
pub fn start_download(release: Release) -> Receiver<UpdateEvent> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let result = download_and_stage(&release);
        let _ = sender.send(UpdateEvent::Downloaded(result));
    });
    receiver
}

fn check_latest() -> Result<Option<Release>, String> {
    let release = fetch_latest()?;
    if release.version.is_newer_than(current_version()) {
        Ok(Some(release))
    } else {
        Ok(None)
    }
}

fn download_and_stage(release: &Release) -> Result<Version, String> {
    let asset = pick_zip(release).ok_or_else(|| "no ZIP for this architecture".to_owned())?;
    if asset.size > MAX_DOWNLOAD_BYTES as u64 {
        return Err("release asset is too large".to_owned());
    }

    let dir = staging_dir();
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let archive = dir.join("download.zip");
    let bytes = http_get(
        &asset.url,
        &[("User-Agent", "Pungkas-updater")],
        MAX_DOWNLOAD_BYTES,
    )?;
    if asset.size > 0 && bytes.len() as u64 != asset.size {
        return Err("downloaded ZIP size does not match the release asset".to_owned());
    }
    fs::write(&archive, &bytes).map_err(|error| error.to_string())?;

    let expected = match asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
    {
        Some(digest) => digest.to_owned(),
        None => fetch_checksum(release, &asset.name)?,
    };

    if let Err(error) = verify_sha256(&archive, &expected) {
        let _ = fs::remove_file(&archive);
        return Err(error);
    }

    let staged = staged_exe_path();
    if let Err(error) = extract_exe(&archive, &staged) {
        let _ = fs::remove_file(&archive);
        return Err(error);
    }
    let _ = fs::remove_file(&archive);

    let hash = sha256_file(&staged)?;
    let pending = Pending {
        version: release.version.to_string(),
        sha256: hash,
    };
    write_pending(&pending)?;
    Ok(release.version)
}

fn fetch_checksum(release: &Release, archive_name: &str) -> Result<String, String> {
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == CHECKSUMS_ASSET)
        .ok_or_else(|| "release has no checksum".to_owned())?;
    let bytes = http_get(
        &asset.url,
        &[("User-Agent", "Pungkas-updater")],
        MAX_CHECKSUM_BYTES,
    )?;
    let text = String::from_utf8(bytes).map_err(|_| "checksum file is not UTF-8".to_owned())?;
    checksum_for(&text, archive_name)
        .map(str::to_owned)
        .ok_or_else(|| "checksum file does not list this ZIP".to_owned())
}

fn write_pending(pending: &Pending) -> Result<(), String> {
    let path = pending_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let body = serde_json::to_vec_pretty(pending).map_err(|error| error.to_string())?;
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create(&temp).map_err(|error| error.to_string())?;
    file.write_all(&body).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())?;
    fs::rename(&temp, &path).map_err(|error| error.to_string())
}

fn read_pending() -> Result<Pending, String> {
    let path = pending_path();
    let metadata = fs::metadata(&path).map_err(|error| error.to_string())?;
    if metadata.len() > MAX_PENDING_BYTES {
        return Err("pending update metadata is too large".to_owned());
    }
    let body = fs::read(&path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&body).map_err(|error| error.to_string())
}

/// Launch the current executable with `--apply-update <pid>`. The caller then
/// closes the window; the helper waits for this process to exit and swaps the
/// executables. Returns before the helper does any work.
pub fn launch_apply() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    std::process::Command::new(exe)
        .arg("--apply-update")
        .arg(std::process::id().to_string())
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Helper entry point. It never shows a window: after the swap it starts the
/// new executable, and on failure it records the reason and tries to reopen
/// the old copy so the user is not left without an app.
pub fn apply_pending_update(parent_pid: u32) {
    if parent_pid == 0 {
        let _ = fs::remove_dir_all(staging_dir());
        record_apply_error("missing parent PID");
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        return;
    }
    wait_for_process(parent_pid);
    if let Err(error) = swap_and_restart() {
        // A failed swap must not leave a "ready to restart" record behind.
        // Otherwise the next launch hides the reason behind a restart button
        // and repeats the same failure. The ZIP can be downloaded again.
        let _ = fs::remove_dir_all(staging_dir());
        record_apply_error(&error);
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
    }
}

fn swap_and_restart() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let staged = staged_exe_path();
    let pending = read_pending()?;
    let version =
        Version::parse(&pending.version).ok_or_else(|| "invalid staged version".to_owned())?;
    if !version.is_newer_than(current_version()) {
        return Err("staged version is not newer than the running build".to_owned());
    }
    if !staged.is_file() {
        return Err("staged executable is missing".to_owned());
    }
    verify_sha256(&staged, &pending.sha256)?;

    let old = exe.with_file_name(format!("pungkas-old-{}.exe", std::process::id()));
    fs::rename(&exe, &old).map_err(|error| format!("could not move old executable: {error}"))?;

    let new = exe.with_file_name(format!("pungkas-new-{}.exe", std::process::id()));
    let _ = fs::remove_file(&new);
    let installed = (|| -> Result<(), String> {
        fs::copy(&staged, &new)
            .map_err(|error| format!("could not write new executable: {error}"))?;
        // Flush the copy before it replaces the real path. A crash after this
        // point leaves either the old exe or a complete new one, never a
        // half-written file at `pungkas.exe`.
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&new)
            .map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        if sha256_file(&new)? != pending.sha256 {
            return Err("copied executable failed its checksum".to_owned());
        }
        fs::rename(&new, &exe).map_err(|error| error.to_string())
    })();

    if let Err(error) = installed {
        let _ = fs::remove_file(&new);
        let _ = fs::rename(&old, &exe);
        return Err(error);
    }

    let _ = fs::remove_dir_all(update_dir());
    match std::process::Command::new(&exe).spawn() {
        Ok(_) => {
            let _ = fs::remove_file(&old);
            Ok(())
        }
        Err(error) => {
            // Put the old build back so the user is not left with a copy that
            // cannot start at all.
            let _ = fs::remove_file(&exe);
            let _ = fs::rename(&old, &exe);
            Err(error.to_string())
        }
    }
}

/// Remove helper copies left beside the executable by an earlier swap.
///
/// The helper runs from `pungkas-old-<pid>.exe`, so it cannot delete its own
/// image. Once the new build starts, the copy is unlocked and can be removed
/// on the next normal launch.
fn cleanup_stale_in(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("pungkas-old-") && name.ends_with(".exe") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Clean helper copies next to the running executable. Missing files, locked
/// files, and an unreadable directory are ignored: cleanup must never stop the
/// app from starting.
pub fn cleanup_stale_executables() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if let Some(dir) = exe.parent() {
        cleanup_stale_in(dir);
    }
}

fn record_apply_error(error: &str) {
    let dir = update_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("last-error.txt"), error);
}

/// Read and clear the reason the previous swap failed. The next launch shows
/// it in the update panel instead of silently reopening the old build.
pub fn take_apply_error() -> Option<String> {
    let path = update_dir().join("last-error.txt");
    let metadata = fs::metadata(&path).ok()?;
    if metadata.len() > 16 * 1024 {
        let _ = fs::remove_file(&path);
        return None;
    }
    let text = fs::read_to_string(&path).ok();
    let _ = fs::remove_file(&path);
    text.map(|text| text.trim().chars().take(500).collect())
        .filter(|text: &String| !text.is_empty())
}

#[cfg(windows)]
fn fetch_latest() -> Result<Release, String> {
    let bytes = http_get(
        API_LATEST,
        &[
            ("User-Agent", "Pungkas-updater"),
            ("Accept", "application/vnd.github+json"),
        ],
        MAX_API_BYTES,
    )?;
    let text = String::from_utf8(bytes).map_err(|_| "GitHub response is not UTF-8".to_owned())?;
    parse_release(&text)
}

#[cfg(not(windows))]
fn fetch_latest() -> Result<Release, String> {
    Err("updates are only available on Windows".to_owned())
}

#[cfg(windows)]
fn http_get(url: &str, headers: &[(&str, &str)], max: usize) -> Result<Vec<u8>, String> {
    net::get(url, headers, max)
}

#[cfg(not(windows))]
fn http_get(_url: &str, _headers: &[(&str, &str)], _max: usize) -> Result<Vec<u8>, String> {
    Err("updates are only available on Windows".to_owned())
}

#[cfg(windows)]
fn wait_for_process(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    if pid == 0 {
        return;
    }
    if let Ok(handle) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        unsafe {
            let _ = WaitForSingleObject(handle, PARENT_WAIT_MS);
            let _ = CloseHandle(handle);
        }
    } else {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[cfg(not(windows))]
fn wait_for_process(_pid: u32) {}

/// URL rules shared by the network layer and its tests.
///
/// Only the GitHub release API and its asset hosts may be contacted. The
/// updater never accepts a URL from release metadata without this check.
#[cfg_attr(not(windows), allow(dead_code))]
mod url {
    pub struct Url {
        pub host: String,
        pub path: String,
    }

    pub fn allowed_host(host: &str) -> bool {
        host == "api.github.com"
            || host == "github.com"
            || host == "objects.githubusercontent.com"
            || host == "githubusercontent.com"
            || host.ends_with(".githubusercontent.com")
    }

    pub fn parse(url: &str) -> Result<Url, String> {
        if url
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
        {
            return Err("URL contains whitespace or control characters".to_owned());
        }
        let rest = url
            .strip_prefix("https://")
            .ok_or_else(|| "only HTTPS URLs are accepted".to_owned())?;
        let rest = rest.split('#').next().unwrap_or(rest);
        let (authority, path) = match rest.split_once('/') {
            Some((authority, path)) => (authority, format!("/{path}")),
            None => (rest, "/".to_owned()),
        };
        if authority.is_empty()
            || authority.contains('@')
            || authority.contains('\\')
            || authority.contains(':')
        {
            return Err("URL authority is not allowed".to_owned());
        }
        let host = authority.to_ascii_lowercase();
        if !allowed_host(&host) {
            return Err(format!("host is not allowed: {host}"));
        }
        Ok(Url { host, path })
    }

    pub fn next(current: &Url, location: &str) -> Result<String, String> {
        let location = location.trim();
        if location.starts_with("https://") {
            Ok(location.to_owned())
        } else if let Some(rest) = location.strip_prefix("//") {
            Ok(format!("https://{rest}"))
        } else if location.starts_with('/') && !location.starts_with("//") {
            Ok(format!("https://{}{location}", current.host))
        } else {
            Err("redirect target is not absolute".to_owned())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_https_github_hosts_are_accepted() {
            assert!(parse("https://api.github.com/repos/a/b").is_ok());
            assert!(parse("https://github.com/a/b/releases").is_ok());
            assert!(parse("https://release-assets.githubusercontent.com/x").is_ok());
            assert!(parse("http://github.com/a").is_err());
            assert!(parse("https://example.com/a").is_err());
            assert!(parse("https://github.com.evil.test/a").is_err());
            assert!(parse("https://github.com@evil.test/a").is_err());
            assert!(parse("https://github.com:443/a").is_err());
            assert!(parse("https://github.com/a b").is_err());
            assert!(parse("https://github.com/a\r\nHost: evil").is_err());
        }

        #[test]
        fn redirects_stay_on_https_and_are_resolved() {
            let current = parse("https://github.com/a/b").unwrap();
            assert_eq!(
                next(&current, "https://objects.githubusercontent.com/x").unwrap(),
                "https://objects.githubusercontent.com/x"
            );
            assert_eq!(
                next(&current, "//objects.githubusercontent.com/x").unwrap(),
                "https://objects.githubusercontent.com/x"
            );
            assert_eq!(
                next(&current, "/other").unwrap(),
                "https://github.com/other"
            );
            assert!(next(&current, "http://github.com/other").is_err());
            assert!(next(&current, "other").is_err());
        }
    }
}

/// Minimal HTTPS GET over the Windows HTTP stack.
///
/// WinHTTP is part of Windows 10/11, follows the system proxy, and reuses the
/// installed TLS roots, so the app does not need to ship a TLS stack.
#[cfg(windows)]
mod net {
    use std::ffi::c_void;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_INSUFFICIENT_BUFFER};
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
        WINHTTP_OPTION_DISABLE_SECURE_PROTOCOL_FALLBACK, WINHTTP_OPTION_REDIRECT_POLICY,
        WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_OPTION_REJECT_USERPWD_IN_URL,
        WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
    };

    use super::url::{next, parse, Url};

    const MAX_REDIRECTS: usize = 5;

    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error() -> u32 {
        unsafe { GetLastError().0 }
    }

    fn set_u32(handle: *mut c_void, option: u32, value: u32) -> Result<(), String> {
        let bytes = value.to_le_bytes();
        unsafe { WinHttpSetOption(Some(handle.cast_const()), option, Some(&bytes)) }
            .map_err(|error| format!("WinHttpSetOption({option}): {error}"))
    }

    fn query_header(request: *mut c_void, flag: u32) -> Option<String> {
        let mut bytes = 0u32;
        // The null-buffer probe is expected to fail with
        // ERROR_INSUFFICIENT_BUFFER while it fills `bytes` with the size the
        // header needs. Treating that expected failure as fatal made every
        // GitHub release redirect look like a missing Location header. A
        // missing header reports a different error and leaves `bytes` at zero.
        let first = unsafe {
            WinHttpQueryHeaders(
                request,
                flag,
                PCWSTR::null(),
                None,
                &mut bytes,
                std::ptr::null_mut(),
            )
        };
        if first.is_err() && last_error() != ERROR_INSUFFICIENT_BUFFER.0 {
            return None;
        }
        if bytes == 0 {
            return None;
        }
        let mut buffer = vec![0u16; (bytes as usize).div_ceil(2) + 1];
        let mut length = bytes;
        unsafe {
            WinHttpQueryHeaders(
                request,
                flag,
                PCWSTR::null(),
                Some(buffer.as_mut_ptr() as *mut c_void),
                &mut length,
                std::ptr::null_mut(),
            )
        }
        .ok()?;
        let chars = (length as usize / 2).min(buffer.len());
        let end = buffer.iter().position(|value| *value == 0).unwrap_or(chars);
        String::from_utf16(&buffer[..end]).ok()
    }

    fn query_status(request: *mut c_void) -> Result<u32, String> {
        let mut status = 0u32;
        let mut length = std::mem::size_of::<u32>() as u32;
        unsafe {
            WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut c_void),
                &mut length,
                std::ptr::null_mut(),
            )
            .map_err(|error| format!("WinHttpQueryHeaders: {error}"))?;
        }
        Ok(status)
    }

    fn check_content_length(request: *mut c_void, max: usize) -> Result<(), String> {
        let mut length = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let result = unsafe {
            WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut length as *mut u32 as *mut c_void),
                &mut size,
                std::ptr::null_mut(),
            )
        };
        if result.is_ok() && length as usize > max {
            return Err("response is larger than the limit".to_owned());
        }
        Ok(())
    }

    fn read_body(request: *mut c_void, max: usize) -> Result<Vec<u8>, String> {
        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            unsafe { WinHttpQueryDataAvailable(request, &mut available) }
                .map_err(|error| format!("WinHttpQueryDataAvailable: {error}"))?;
            if available == 0 {
                break;
            }
            let remaining = max.saturating_sub(body.len());
            if available as usize > remaining {
                return Err("download is larger than the limit".to_owned());
            }
            let mut chunk = vec![0u8; available as usize];
            let mut read = 0u32;
            unsafe {
                WinHttpReadData(
                    request,
                    chunk.as_mut_ptr() as *mut c_void,
                    available,
                    &mut read,
                )
                .map_err(|error| format!("WinHttpReadData: {error}"))?;
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > max {
                return Err("download is larger than the limit".to_owned());
            }
        }
        Ok(body)
    }

    fn request(url: &Url, headers: &[(&str, &str)], max: usize) -> Result<(u32, Vec<u8>), String> {
        for (name, value) in headers {
            if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
                return Err("invalid HTTP header".to_owned());
            }
        }

        let agent = wide("Pungkas-updater");
        let session = unsafe {
            WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        };
        if session.is_null() {
            return Err(format!("WinHttpOpen: {}", last_error()));
        }
        let session = Handle(session);
        unsafe {
            let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 60_000);
        }

        let tls = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        if set_u32(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, tls).is_err() {
            // Windows 10 builds before TLS 1.3 support accept only TLS 1.2.
            set_u32(
                session.0,
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
            )?;
        }
        let _ = set_u32(
            session.0,
            WINHTTP_OPTION_DISABLE_SECURE_PROTOCOL_FALLBACK,
            1,
        );
        let _ = set_u32(session.0, WINHTTP_OPTION_REJECT_USERPWD_IN_URL, 1);
        set_u32(
            session.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;

        let host = wide(&url.host);
        let connection = unsafe {
            WinHttpConnect(
                session.0,
                PCWSTR(host.as_ptr()),
                INTERNET_DEFAULT_HTTPS_PORT,
                0,
            )
        };
        if connection.is_null() {
            return Err(format!("WinHttpConnect: {}", last_error()));
        }
        let connection = Handle(connection);

        let verb = wide("GET");
        let path = wide(&url.path);
        let request = unsafe {
            WinHttpOpenRequest(
                connection.0,
                PCWSTR(verb.as_ptr()),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        };
        if request.is_null() {
            return Err(format!("WinHttpOpenRequest: {}", last_error()));
        }
        let request = Handle(request);

        let header_text: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        let header_wide: Vec<u16> = header_text.encode_utf16().collect();
        unsafe {
            WinHttpSendRequest(request.0, Some(&header_wide), None, 0, 0, 0)
                .map_err(|error| format!("WinHttpSendRequest: {error}"))?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut())
                .map_err(|error| format!("WinHttpReceiveResponse: {error}"))?;
        }

        let status = query_status(request.0)?;
        check_content_length(request.0, max)?;
        let body = if status == 200 {
            read_body(request.0, max)?
        } else {
            Vec::new()
        };
        if (300..400).contains(&status) {
            let location = query_header(request.0, WINHTTP_QUERY_LOCATION)
                .ok_or_else(|| "redirect without a Location header".to_owned())?;
            return Ok((status, location.into_bytes()));
        }
        Ok((status, body))
    }

    pub fn get(url: &str, headers: &[(&str, &str)], max: usize) -> Result<Vec<u8>, String> {
        let mut current = url.to_owned();
        for _ in 0..=MAX_REDIRECTS {
            let parsed = parse(&current)?;
            let (status, body) = request(&parsed, headers, max)?;
            match status {
                200 => return Ok(body),
                301 | 302 | 303 | 307 | 308 => {
                    let location = String::from_utf8(body)
                        .map_err(|_| "redirect Location is not UTF-8".to_owned())?;
                    current = next(&parsed, &location)?;
                    parse(&current)?;
                }
                _ => return Err(format!("HTTP {status}")),
            }
        }
        Err("too many redirects".to_owned())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Regression: GitHub answers a release asset URL with a 302 whose
        /// `Location` is read through a null-buffer probe. WinHTTP reports
        /// ERROR_INSUFFICIENT_BUFFER on that probe; treating it as a failure
        /// made every update fail with "redirect without a Location header".
        #[test]
        fn github_release_download_reports_a_redirect_location() {
            let url = parse(
                "https://github.com/ASQAL90/Pungkas/releases/download/v0.1.1/Pungkas-0.1.1-windows-x64.zip",
            )
            .unwrap();
            let (status, body) =
                request(&url, &[("User-Agent", "Pungkas-updater-test")], 64 * 1024)
                    .expect("release request");
            assert!(
                (300..400).contains(&status),
                "expected a redirect, got HTTP {status}"
            );
            let location = String::from_utf8(body).expect("Location should be UTF-8");
            assert!(
                next(&url, &location).is_ok(),
                "unexpected Location: {location}"
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parses_tags_and_pads_parts() {
        assert_eq!(
            Version::parse("v1.2.3"),
            Some(Version {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
        assert_eq!(
            Version::parse("2"),
            Some(Version {
                major: 2,
                minor: 0,
                patch: 0
            })
        );
        assert_eq!(
            Version::parse("2.4"),
            Some(Version {
                major: 2,
                minor: 4,
                patch: 0
            })
        );
        assert!(Version::parse("v1.2.3-beta").is_none());
        assert!(Version::parse("").is_none());
    }

    #[test]
    fn newer_versions_sort_numerically() {
        let old = Version::parse("0.9.9").unwrap();
        let new = Version::parse("0.10.0").unwrap();
        assert!(new.is_newer_than(old));
        assert!(!old.is_newer_than(new));
        assert!(!old.is_newer_than(old));
    }

    #[test]
    fn release_parsing_keeps_assets_and_rejects_drafts() {
        let release = parse_release(
            r#"{
                "tag_name": "v0.2.0",
                "body": "Ringkasan\n- Riwayat bisa diekspor.",
                "assets": [
                    {
                        "name": "Pungkas-0.2.0-windows-x64.zip",
                        "browser_download_url": "https://example.test/x64.zip",
                        "size": 123,
                        "digest": "sha256:abc"
                    }
                ]
            }"#,
        )
        .unwrap();
        assert_eq!(release.version, Version::parse("0.2.0").unwrap());
        assert!(release.notes.contains("Riwayat"));
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].digest.as_deref(), Some("sha256:abc"));

        assert!(parse_release(r#"{"tag_name":"v0.2.0","draft":true}"#).is_err());
        assert!(parse_release(r#"{"tag_name":"nightly"}"#).is_err());
    }

    #[test]
    fn staging_is_separated_by_architecture() {
        let dir = staging_dir();
        assert_eq!(
            dir.file_name().and_then(|name| name.to_str()),
            Some(target_suffix())
        );
        assert_eq!(
            pending_path().parent(),
            Some(staging_dir().as_path()),
            "pending.json must live beside its own executable"
        );
        assert_eq!(staged_exe_path().parent(), Some(staging_dir().as_path()));
    }

    #[test]
    fn asset_picker_matches_the_running_architecture() {
        let release = parse_release(
            r#"{
                "tag_name": "v0.2.0",
                "assets": [
                    {"name":"Pungkas-0.2.0-windows-x64.zip","browser_download_url":"https://example.test/x64.zip"},
                    {"name":"Pungkas-0.2.0-windows-x86.zip","browser_download_url":"https://example.test/x86.zip"},
                    {"name":"SHA256SUMS.txt","browser_download_url":"https://example.test/sums"}
                ]
            }"#,
        )
        .unwrap();
        let chosen = pick_zip(&release).unwrap();
        assert_eq!(
            chosen.name,
            format!("Pungkas-0.2.0-{}.zip", target_suffix())
        );
        assert!(!chosen.url.is_empty());
    }

    #[test]
    fn asset_picker_rejects_a_zip_from_an_older_release() {
        let release = parse_release(
            r#"{
                "tag_name": "v0.2.0",
                "assets": [
                    {"name":"Pungkas-0.1.0-windows-x64.zip","browser_download_url":"https://example.test/old.zip"},
                    {"name":"Pungkas-0.1.0-windows-x86.zip","browser_download_url":"https://example.test/old-x86.zip"}
                ]
            }"#,
        )
        .unwrap();
        assert!(pick_zip(&release).is_none());
    }

    #[test]
    fn checksum_must_be_a_full_sha256_digest() {
        let path = Path::new("unused-for-format-check");
        assert!(verify_sha256(path, "").is_err());
        assert!(verify_sha256(path, "abc").is_err());
        assert!(verify_sha256(path, &"z".repeat(64)).is_err());
    }

    #[test]
    fn release_notes_are_bounded() {
        let body = "x".repeat(MAX_NOTES_CHARS + 100);
        let json = format!(r#"{{"tag_name":"v0.2.0","body":"{body}"}}"#);
        let release = parse_release(&json).unwrap();
        assert_eq!(release.notes.chars().count(), MAX_NOTES_CHARS);
    }

    #[test]
    fn checksum_list_finds_only_the_requested_file() {
        let text = "\
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  Pungkas-0.1.0-windows-x64.zip
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *Pungkas-0.1.0-windows-x86.zip
";
        assert_eq!(
            checksum_for(text, "Pungkas-0.1.0-windows-x64.zip"),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            checksum_for(text, "Pungkas-0.1.0-windows-x86.zip"),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert!(checksum_for(text, "missing.zip").is_none());
    }

    #[test]
    fn archive_extraction_accepts_the_packaged_folder() {
        let dir = std::env::temp_dir().join(format!("pungkas-update-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("release.zip");
        {
            let file = fs::File::create(&archive_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            writer
                .start_file("Pungkas-0.1.0-windows-x64/pungkas.exe", options)
                .unwrap();
            writer.write_all(b"not really an exe").unwrap();
            writer.finish().unwrap();
        }

        let staged = dir.join("staged.exe");
        extract_exe(&archive_path, &staged).unwrap();
        assert_eq!(fs::read(&staged).unwrap(), b"not really an exe");
        assert!(!dir.join("staged.tmp").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn archive_without_the_executable_is_rejected() {
        let dir = std::env::temp_dir().join(format!("pungkas-update-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive_path = dir.join("release.zip");
        {
            let file = fs::File::create(&archive_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            writer.start_file("README.txt", options).unwrap();
            writer.write_all(b"hello").unwrap();
            writer.finish().unwrap();
        }

        let staged = dir.join("staged.exe");
        assert!(extract_exe(&archive_path, &staged).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn repo_constant_matches_the_package_repository() {
        assert_eq!(
            env!("CARGO_PKG_REPOSITORY"),
            "https://github.com/ASQAL90/Pungkas"
        );
    }

    #[test]
    fn stale_helper_copies_are_removed_without_touching_other_files() {
        let dir = std::env::temp_dir().join(format!("pungkas-cleanup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for name in [
            "pungkas.exe",
            "pungkas-old-123.exe",
            "pungkas-new-123.exe",
            "notes.txt",
        ] {
            fs::write(dir.join(name), b"x").unwrap();
        }

        cleanup_stale_in(&dir);

        assert!(!dir.join("pungkas-old-123.exe").exists());
        assert!(dir.join("pungkas.exe").exists());
        assert!(dir.join("pungkas-new-123.exe").exists());
        assert!(dir.join("notes.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
