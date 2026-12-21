//! Locale-tolerant matching of the stock hidden-icons chevron button.
//!
//! Windows localizes the chevron's accessible name, so the matcher prefers the
//! automation id and class name, then the English name, then the Windows 11
//! `SystemTray.NormalButton` / `SystemTrayIcon` pair with a leftmost-tray
//! tie-break. The selection is pure and unit tested without UI Automation.

/// One Invoke-capable taskbar button identity read from UI Automation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OverflowCandidate {
    /// Accessible name in the user's display language.
    pub(super) name: String,
    /// Automation id, independent of the display language on most builds.
    pub(super) automation_id: String,
    /// Window class name, independent of the display language.
    pub(super) class_name: String,
    /// Help text / tooltip in the user's display language.
    pub(super) help: String,
    /// Left edge of the bounding rectangle, used as the tray-order fallback.
    pub(super) left: i32,
}

/// How strongly a taskbar button identity names the hidden-icons chevron.
///
/// 3 is a locale-independent automation-id or class-name match, 2 is the
/// English chevron name, 1 is the Windows 11 chevron's class/automation-id
/// pair (`SystemTray.NormalButton` + `SystemTrayIcon`), and 0 is no match.
fn overflow_hint(candidate: &OverflowCandidate) -> u8 {
    let id = candidate.automation_id.to_ascii_lowercase();
    let class = candidate.class_name.to_ascii_lowercase();
    if id.contains("overflow")
        || id.contains("hidden")
        || id.contains("chevron")
        || class.contains("overflow")
        || class.contains("chevron")
        || class.contains("hidden")
    {
        return 3;
    }
    let name = candidate.name.to_ascii_lowercase();
    let help = candidate.help.to_ascii_lowercase();
    if name.contains("hidden icons")
        || help.contains("hidden icons")
        || name.contains("hidden icon")
        || help.contains("hidden icon")
    {
        return 2;
    }
    if id == "systemtrayicon" && class == "systemtray.normalbutton" {
        return 1;
    }
    0
}

/// Pick the overflow button among the taskbar's Invoke-capable buttons.
///
/// The strongest hint wins. When several buttons share the strongest hint
/// (Windows 11 gives the chevron, the emoji panel, the touch keyboard and the
/// input indicator the same class/id pair), the leftmost tray button wins
/// because the chevron leads the notification area while those buttons sit to
/// its right.
pub(super) fn pick_overflow(candidates: &[OverflowCandidate]) -> Option<usize> {
    let hints: Vec<u8> = candidates.iter().map(overflow_hint).collect();
    let best = hints.iter().copied().max().unwrap_or(0);
    if best == 0 {
        return None;
    }
    candidates
        .iter()
        .enumerate()
        .filter(|(index, _)| hints[*index] == best)
        .min_by(|(_, left), (_, right)| {
            (left.left, &left.automation_id, &left.name).cmp(&(
                right.left,
                &right.automation_id,
                &right.name,
            ))
        })
        .map(|(index, _)| index)
}

/// Whether a UIA control identity is overflow chrome rather than a hidden icon.
///
/// The automation id check is locale-independent; the English names stay as a
/// fallback for builds that expose no id on the flyout settings row.
pub(super) fn is_overflow_chrome(name: &str, automation_id: &str) -> bool {
    let id = automation_id.to_ascii_lowercase();
    if id.contains("settings") || id.contains("showhidden") {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower == "show hidden icons" || lower == "settings" || lower == "taskbar settings"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        name: &str,
        automation_id: &str,
        class_name: &str,
        help: &str,
        left: i32,
    ) -> OverflowCandidate {
        OverflowCandidate {
            name: String::from(name),
            automation_id: String::from(automation_id),
            class_name: String::from(class_name),
            help: String::from(help),
            left,
        }
    }

    #[test]
    fn overflow_button_matches_localized_names_by_class_and_id_pair() {
        let localized = [
            candidate(
                "Anzeigesymbole einblenden",
                "SystemTrayIcon",
                "SystemTray.NormalButton",
                "",
                900,
            ),
            candidate(
                "Afficher les icônes cachées",
                "NotifyItemIcon",
                "SystemTray.NormalButton",
                "",
                940,
            ),
            candidate("Show hidden icons", "Other", "Button", "", 980),
        ];
        // No keyword or English match: the Windows 11 class/id pair wins.
        let pair = [localized[0].clone(), localized[1].clone()];
        assert_eq!(pick_overflow(&pair), Some(0));
        // An English name outranks the generic pair.
        assert_eq!(pick_overflow(&localized), Some(2));
    }

    #[test]
    fn several_tray_pair_buttons_resolve_to_the_leftmost_chevron() {
        let candidates = [
            candidate(
                "Emoji",
                "SystemTrayIcon",
                "SystemTray.NormalButton",
                "",
                1100,
            ),
            candidate("", "SystemTrayIcon", "SystemTray.NormalButton", "", 880),
            candidate(
                "Touch keyboard",
                "SystemTrayIcon",
                "SystemTray.NormalButton",
                "",
                1040,
            ),
            candidate("Clock", "SystemTrayIcon", "ClockButton", "", 1200),
        ];
        assert_eq!(
            pick_overflow(&candidates),
            Some(1),
            "the chevron leads the tray"
        );
        assert_eq!(
            overflow_hint(&candidates[3]),
            0,
            "other classes are ignored"
        );
    }

    #[test]
    fn automation_id_and_class_keywords_are_locale_independent() {
        let by_id = [candidate("", "ShowHiddenIconsButton", "Button", "", 700)];
        assert_eq!(overflow_hint(&by_id[0]), 3);
        assert_eq!(pick_overflow(&by_id), Some(0));
        let by_class = [candidate("", "", "OverflowChevron", "", 700)];
        assert_eq!(overflow_hint(&by_class[0]), 3);
        let by_help = [candidate("", "", "", "Show hidden icons", 700)];
        assert_eq!(overflow_hint(&by_help[0]), 2);
        assert_eq!(
            pick_overflow(&[candidate("Start", "", "Button", "", 10)]),
            None
        );
        assert_eq!(pick_overflow(&[]), None);
    }

    #[test]
    fn overflow_chrome_checks_automation_id_before_the_english_fallback() {
        assert!(is_overflow_chrome("Paramètres", "TaskbarSettings"));
        assert!(is_overflow_chrome("x", "ShowHiddenIcons"));
        assert!(is_overflow_chrome("Show hidden icons", ""));
        assert!(is_overflow_chrome("Taskbar settings", ""));
        assert!(!is_overflow_chrome("Docker Desktop", "NotifyItemIcon"));
        assert!(!is_overflow_chrome("USB eject", ""));
    }
}
