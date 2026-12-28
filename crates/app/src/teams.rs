//! Pure parsers for Teams' own notification preferences in its local cache.
//!
//! New Teams stores these values in its WebView IndexedDB cache. The cache is
//! only a best-effort source: it can be compacted into compressed `.ldb` files,
//! and the app must still work when the record cannot be read.

const TEAMS_DND_NEEDLE: &[u8] = b"respectOsDnDForCustomToasts";
const TEAMS_MUTE_ALL_NEEDLE: &[u8] = b"muteGenericNotifications";

/// What Teams will do with ordinary notifications while Windows DND is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamsNotificationState {
    /// Teams' "respect Windows DND" toggle is On.
    DndOn,
    /// Teams' "Mute all notifications (except calls and meetings)" toggle is On.
    /// Teams disables its DND toggle in this state, but ordinary toast
    /// notifications are already muted.
    MutedAll,
    /// Teams' DND toggle is Off and Mute all is not On.
    DndOff,
    /// The cache did not contain a readable preference.
    Unknown,
}

impl TeamsNotificationState {
    /// True when Teams is already quiet enough for a focus session.
    pub fn is_protected(self) -> bool {
        matches!(self, Self::DndOn | Self::MutedAll)
    }

    /// True only when Teams is readable and still needs the DND guide.
    pub fn needs_action(self) -> bool {
        matches!(self, Self::DndOff)
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_toggle_after_last(bytes: &[u8], needle: &[u8]) -> Option<bool> {
    let mut offset = 0;
    let mut last = None;
    while let Some(found) = find_subslice(&bytes[offset..], needle) {
        let index = offset + found;
        last = Some(index);
        offset = index + needle.len();
    }
    let index = last?;
    let start = index + needle.len();
    let end = (start + 24).min(bytes.len());
    let tail = &bytes[start..end];
    let on = find_subslice(tail, b"On");
    let off = find_subslice(tail, b"Off");
    match (on, off) {
        (Some(on), Some(off)) => Some(on < off),
        (Some(_), None) => Some(true),
        (None, Some(_)) => Some(false),
        (None, None) => None,
    }
}

/// True when a process name belongs to new or classic Microsoft Teams.
///
/// The updater and the shared WebView2 runtime are not Teams itself.
pub fn is_teams_process_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("ms-teams.exe") || name.eq_ignore_ascii_case("Teams.exe")
}

/// Whether the Teams guide should open when a timer starts.
///
/// Installation alone is not enough: Teams must be running. A confirmed safe
/// state (DND On or Mute all On) never opens the guide. When the cache is
/// readable as Off it always opens; when it is unreadable, the existing
/// one-time `tutorial_done` rule still decides.
pub fn teams_guide_needed(
    teams_running: bool,
    tutorial_done: bool,
    state: TeamsNotificationState,
) -> bool {
    teams_running && !state.is_protected() && (!tutorial_done || state.needs_action())
}

/// Combine the two Teams preferences that can make ordinary Teams toasts quiet.
///
/// DND On and Mute all both count as safe, even if the other field is stale.
/// When only the mute field is readable as Off, the DND state is still unknown.
pub fn parse_teams_notification_state(bytes: &[u8]) -> TeamsNotificationState {
    let dnd = parse_toggle_after_last(bytes, TEAMS_DND_NEEDLE);
    let muted = parse_toggle_after_last(bytes, TEAMS_MUTE_ALL_NEEDLE);
    if dnd == Some(true) {
        TeamsNotificationState::DndOn
    } else if muted == Some(true) {
        TeamsNotificationState::MutedAll
    } else if dnd == Some(false) {
        TeamsNotificationState::DndOff
    } else {
        TeamsNotificationState::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_latest_teams_dnd_preference_from_indexeddb_bytes() {
        let mut bytes = b"junkrespectOsDnDForCustomToasts\"\x03On{Cmore".to_vec();
        bytes.extend_from_slice(b"junkrespectOsDnDForCustomToasts\"\x03Off{Cmore");
        assert_eq!(
            parse_teams_notification_state(&bytes),
            TeamsNotificationState::DndOff
        );

        let on = b"junkrespectOsDnDForCustomToasts\"\x03On{Cmore";
        assert_eq!(
            parse_teams_notification_state(on),
            TeamsNotificationState::DndOn
        );
        assert_eq!(
            parse_teams_notification_state(b"no setting here"),
            TeamsNotificationState::Unknown
        );
    }

    #[test]
    fn mute_all_notifications_counts_as_protected() {
        let muted = b"junkmuteGenericNotifications\"\x03On{Cmore";
        assert_eq!(
            parse_teams_notification_state(muted),
            TeamsNotificationState::MutedAll
        );

        let dnd_off_muted =
            b"respectOsDnDForCustomToasts\"\x03Off{CmoremuteGenericNotifications\"\x03On{Cmore";
        assert_eq!(
            parse_teams_notification_state(dnd_off_muted),
            TeamsNotificationState::MutedAll
        );
    }

    #[test]
    fn dnd_on_wins_when_both_settings_are_on() {
        let bytes =
            b"muteGenericNotifications\"\x03On{CmorerespectOsDnDForCustomToasts\"\x03On{Cmore";
        assert_eq!(
            parse_teams_notification_state(bytes),
            TeamsNotificationState::DndOn
        );
    }

    #[test]
    fn dnd_off_with_mute_off_is_off_but_mute_off_alone_is_unknown() {
        let both_off =
            b"respectOsDnDForCustomToasts\"\x03Off{CmoremuteGenericNotifications\"\x03Off{Cmore";
        assert_eq!(
            parse_teams_notification_state(both_off),
            TeamsNotificationState::DndOff
        );

        let dnd_off_without_mute = b"respectOsDnDForCustomToasts\"\x03Off{Cmore";
        assert_eq!(
            parse_teams_notification_state(dnd_off_without_mute),
            TeamsNotificationState::DndOff
        );

        let mute_off_only = b"muteGenericNotifications\"\x03Off{Cmore";
        assert_eq!(
            parse_teams_notification_state(mute_off_only),
            TeamsNotificationState::Unknown
        );
    }

    #[test]
    fn reads_the_latest_mute_all_preference() {
        let mut bytes =
            b"respectOsDnDForCustomToasts\"\x03Off{CmoremuteGenericNotifications\"\x03On{Cmore"
                .to_vec();
        bytes.extend_from_slice(b"muteGenericNotifications\"\x03Off{Cmore");
        assert_eq!(
            parse_teams_notification_state(&bytes),
            TeamsNotificationState::DndOff
        );

        let mut latest_on =
            b"respectOsDnDForCustomToasts\"\x03Off{CmoremuteGenericNotifications\"\x03Off{Cmore"
                .to_vec();
        latest_on.extend_from_slice(b"muteGenericNotifications\"\x03On{Cmore");
        assert_eq!(
            parse_teams_notification_state(&latest_on),
            TeamsNotificationState::MutedAll
        );
    }

    #[test]
    fn state_helpers_distinguish_safe_off_and_unknown() {
        assert!(TeamsNotificationState::DndOn.is_protected());
        assert!(TeamsNotificationState::MutedAll.is_protected());
        assert!(!TeamsNotificationState::DndOff.is_protected());
        assert!(!TeamsNotificationState::Unknown.is_protected());

        assert!(TeamsNotificationState::DndOff.needs_action());
        assert!(!TeamsNotificationState::DndOn.needs_action());
        assert!(!TeamsNotificationState::MutedAll.needs_action());
        assert!(!TeamsNotificationState::Unknown.needs_action());
    }

    #[test]
    fn recognises_new_and_classic_teams_process_names() {
        assert!(is_teams_process_name("ms-teams.exe"));
        assert!(is_teams_process_name("MS-TEAMS.EXE"));
        assert!(is_teams_process_name("Teams.exe"));
        assert!(!is_teams_process_name("ms-teamsupdate.exe"));
        assert!(!is_teams_process_name("msedgewebview2.exe"));
        assert!(!is_teams_process_name("Teams.exe.bak"));
    }

    #[test]
    fn guide_opens_for_off_teams_but_stays_closed_for_muted_all() {
        assert!(!teams_guide_needed(
            false,
            false,
            TeamsNotificationState::DndOff
        ));
        assert!(teams_guide_needed(
            true,
            false,
            TeamsNotificationState::DndOff
        ));
        assert!(teams_guide_needed(
            true,
            true,
            TeamsNotificationState::DndOff
        ));
        assert!(teams_guide_needed(
            true,
            false,
            TeamsNotificationState::Unknown
        ));
        assert!(!teams_guide_needed(
            true,
            true,
            TeamsNotificationState::Unknown
        ));
        assert!(!teams_guide_needed(
            true,
            false,
            TeamsNotificationState::MutedAll
        ));
        assert!(!teams_guide_needed(
            true,
            true,
            TeamsNotificationState::MutedAll
        ));
        assert!(!teams_guide_needed(
            true,
            false,
            TeamsNotificationState::DndOn
        ));
    }
}
