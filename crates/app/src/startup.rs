//! "Start with Windows" through the per-user Run key.
//!
//! The key lives under `HKCU`, so enabling the option needs no administrator
//! rights. Pungkas owns a single value there and removes only that value when
//! the option is turned off. The command builder stays platform-neutral so the
//! host tests can check the quoting.

use std::path::Path;

/// Windows reads this key for every user at sign-in.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The only value Pungkas writes. Other programs keep their own values.
pub const VALUE_NAME: &str = "Pungkas";

/// The command line stored in the Run key. The quotes keep an install path with
/// spaces in one piece.
pub fn command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Write or remove the Run value. Deleting a value that is already absent is a
/// success, so the call can be repeated on every launch.
#[cfg(windows)]
pub fn apply(enabled: bool) -> std::io::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn check(status: WIN32_ERROR) -> std::io::Result<()> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(status.0 as i32))
        }
    }

    let key = wide(RUN_KEY);
    let name = wide(VALUE_NAME);
    let mut handle = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        )
    };
    check(status)?;

    let outcome = if enabled {
        std::env::current_exe().and_then(|exe| {
            let text = command(&exe);
            let mut data: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            // REG_SZ stores the terminating NUL as part of the data.
            data.extend_from_slice(&0u16.to_le_bytes());
            let status =
                unsafe { RegSetValueExW(handle, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&data)) };
            check(status)
        })
    } else {
        let status = unsafe { RegDeleteValueW(handle, PCWSTR(name.as_ptr())) };
        if status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            check(status)
        }
    };

    unsafe {
        let _ = RegCloseKey(handle);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_is_quoted_for_paths_with_spaces() {
        assert_eq!(
            command(Path::new(r"C:\Program Files\Pungkas\pungkas.exe")),
            r#""C:\Program Files\Pungkas\pungkas.exe""#
        );
    }

    #[test]
    fn only_the_pungkas_value_is_owned() {
        assert_eq!(VALUE_NAME, "Pungkas");
        assert!(RUN_KEY.ends_with(r"CurrentVersion\Run"));
    }
}
