//! Deterministic fixtures for the bar roster, catalog, tray and media scenes.
//!
//! Every value here is fixed headless data: no disk, network, registry or OS
//! read, and no shipped asset. The app, catalog and media fixtures share one
//! painted icon set and one pink-violet artwork palette so snapshots stay
//! repeatable across machines.

use std::sync::Arc;

use openotch_platform::audio::AudioSnapshot;
use openotch_platform::bluetooth::{
    BluetoothAudioRole, BluetoothAudioStatus, BluetoothDevice, BluetoothSecondLine,
    BluetoothSnapshot, BluetoothTransport,
};
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::media::{Artwork, MediaSnapshot};
use openotch_platform::notifications::{
    NotificationAccess, NotificationItem, NotificationSnapshot,
};
use openotch_platform::radios::RadioSnapshot;
use openotch_platform::recent::FIXTURE_NOW_UNIX_SECS;
use openotch_platform::system::SystemSnapshot;
use openotch_platform::taskbar::{
    AppEntry, AppId, AppWindow, AppsSnapshot, CatalogEntry, CatalogLauncher, CatalogSnapshot,
    IconImage,
};
use openotch_platform::tray_overflow::{
    RemovableDrive, RemovableSnapshot, TrayIcon, TrayOverflowSnapshot,
};
use openotch_platform::wifi::{WifiConnection, WifiIssue, WifiNetwork, WifiSecurity, WifiSnapshot};

use super::super::fixture_icons::FixtureIcon;
use super::{BarApps, BarTray};
use crate::system::SystemState;

impl BarApps {
    /// The deterministic fixture shared by the four headless bar scenes.
    ///
    /// It covers two pinned apps (one written after a running app so the view
    /// proves the regrouping), a multi-window app with one minimized window, a
    /// packaged identity, a long name and an app without an icon.
    #[must_use]
    pub fn fixture() -> Self {
        let mut state = Self::default();
        let apps = vec![
            fixture_entry(
                r"c:\windows\explorer.exe",
                "File Explorer",
                false,
                false,
                &[(102, "Projects", false), (103, "Downloads", true)],
                Some(FixtureIcon::Explorer.art()),
            ),
            fixture_entry(
                r"c:\windows\system32\notepad.exe",
                "Notepad",
                true,
                true,
                &[(101, "Untitled - Notepad", false)],
                Some(FixtureIcon::Notepad.art()),
            ),
            fixture_entry(
                "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                "Calculator",
                false,
                false,
                &[(104, "Calculator", false)],
                Some(FixtureIcon::Calculator.art()),
            ),
            fixture_entry(
                r"c:\openotch\apps\media player.exe",
                "Media Player",
                true,
                false,
                &[(105, "Now playing", false)],
                Some(FixtureIcon::MediaPlayer.art()),
            ),
            fixture_entry(
                r"c:\windows\system32\wt.exe",
                "Windows Terminal",
                false,
                false,
                &[(106, "Windows PowerShell", true)],
                Some(FixtureIcon::Terminal.art()),
            ),
            fixture_entry(
                r"lnk:c:\openotch\apps\design review.lnk",
                "Design Review Studio",
                false,
                false,
                &[(107, "Weekly review", false)],
                None,
            ),
        ];
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }

    /// The canonical wider fixture of twelve apps for overflow scenes.
    #[must_use]
    pub fn fixture_overflow() -> Self {
        Self::fixture_many(12)
    }

    /// The deterministic fixture with exactly `count` apps.
    ///
    /// The base fixture supplies six apps; extra apps reuse the neutral
    /// overflow marks and synthetic names, never a shipped logo.
    #[must_use]
    pub fn fixture_many(count: usize) -> Self {
        let mut state = Self::fixture();
        let mut apps = state.snapshot.apps.clone();
        if count <= apps.len() {
            apps.truncate(count);
        } else {
            for offset in 0..(count - apps.len()) {
                let number = offset + 7;
                let name = format!("Extra App {number}");
                let id = format!("extra-app-{number}");
                let title = format!("Window {number}");
                apps.push(fixture_entry(
                    &id,
                    &name,
                    false,
                    false,
                    &[(200 + offset as i64, title.as_str(), false)],
                    Some(FixtureIcon::Extra((offset % 6) as u8).art()),
                ));
            }
        }
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }

    /// The deterministic installed-app fixture: twenty A-Z entries, one New.
    ///
    /// Icons reuse the painted fixture marks so the fixture renders without
    /// the Shell. Exactly one entry ("Photos") was installed two days before
    /// [`FIXTURE_NOW_UNIX_SECS`]; the others are unknown or older than the
    /// seven-day New window.
    #[must_use]
    pub fn fixture_catalog() -> CatalogSnapshot {
        let new_at = FIXTURE_NOW_UNIX_SECS.saturating_sub(2 * 86_400);
        let old_at = FIXTURE_NOW_UNIX_SECS.saturating_sub(30 * 86_400);
        let explorer = FixtureIcon::Explorer.art();
        let notepad = FixtureIcon::Notepad.art();
        let calculator = FixtureIcon::Calculator.art();
        let media = FixtureIcon::MediaPlayer.art();
        let terminal = FixtureIcon::Terminal.art();
        let extra0 = FixtureIcon::Extra(0).art();
        let extra1 = FixtureIcon::Extra(1).art();
        let extra2 = FixtureIcon::Extra(2).art();
        let extra3 = FixtureIcon::Extra(3).art();
        let extra4 = FixtureIcon::Extra(4).art();
        let extra5 = FixtureIcon::Extra(5).art();
        let entries = vec![
            catalog_aumid(
                "Alarms",
                "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App",
                0,
                &extra0,
            ),
            catalog_aumid(
                "Calculator",
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                old_at,
                &calculator,
            ),
            catalog_shortcut("Calendar", r"C:\Openotch\Apps\Calendar.lnk", 0, &extra1),
            catalog_aumid(
                "Camera",
                "Microsoft.WindowsCamera_8wekyb3d8bbwe!App",
                0,
                &extra2,
            ),
            catalog_aumid(
                "Clock",
                "Microsoft.WindowsAlarms_8wekyb3d8bbwe!ClockApp",
                0,
                &extra3,
            ),
            catalog_exe(
                "Command Prompt",
                r"C:\Windows\System32\cmd.exe",
                0,
                &terminal,
            ),
            catalog_shortcut(
                "Design Review",
                r"C:\Openotch\Apps\Design Review.lnk",
                0,
                &extra4,
            ),
            catalog_exe("File Explorer", r"C:\Windows\explorer.exe", 0, &explorer),
            catalog_exe(
                "Media Player",
                r"C:\Openotch\Apps\Media Player.exe",
                0,
                &media,
            ),
            catalog_aumid(
                "Microsoft Store",
                "Microsoft.WindowsStore_8wekyb3d8bbwe!App",
                0,
                &extra5,
            ),
            catalog_exe(
                "Notepad",
                r"C:\Windows\System32\Notepad.exe",
                old_at,
                &notepad,
            ),
            catalog_shortcut("Paint", r"C:\Openotch\Apps\Paint.lnk", 0, &extra0),
            catalog_aumid(
                "Photos",
                "Microsoft.Windows.Photos_8wekyb3d8bbwe!App",
                new_at,
                &extra1,
            ),
            catalog_shortcut("Settings", r"C:\Openotch\Apps\Settings.lnk", 0, &extra2),
            catalog_exe(
                "Snipping Tool",
                r"C:\Openotch\Apps\Snipping Tool.exe",
                0,
                &extra3,
            ),
            catalog_aumid(
                "Sticky Notes",
                "Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe!App",
                0,
                &extra4,
            ),
            catalog_exe("Terminal", r"C:\Windows\System32\wt.exe", 0, &terminal),
            catalog_aumid(
                "Weather",
                "Microsoft.BingWeather_8wekyb3d8bbwe!App",
                0,
                &extra5,
            ),
            catalog_shortcut(
                "Windows Security",
                r"C:\Openotch\Apps\Windows Security.lnk",
                0,
                &extra0,
            ),
            catalog_exe("WordPad", r"C:\Openotch\Apps\WordPad.exe", 0, &extra1),
        ];
        CatalogSnapshot {
            entries,
            unavailable: None,
        }
    }

    /// The two roster apps pinned by the base [`Self::fixture`]:
    /// Notepad and Media Player, expressed as their catalog ids.
    #[must_use]
    pub fn fixture_base_start_pins() -> Vec<String> {
        vec![
            String::from(r"c:\windows\system32\notepad.exe"),
            String::from(r"c:\openotch\apps\media player.exe"),
        ]
    }

    /// The persisted Start pin list backing [`Self::fixture_pinned_many`]:
    /// every catalog id in A-Z order. Scenes assign it explicitly so pinned
    /// cells resolve from the catalog.
    #[must_use]
    pub fn fixture_start_pins() -> Vec<String> {
        Self::fixture_catalog()
            .entries
            .into_iter()
            .map(|entry| entry.id.as_str().to_owned())
            .collect()
    }

    /// The deterministic twenty-app pinned fixture: the installed A-Z names.
    ///
    /// Every entry reuses a catalog id, name and artwork so the pinned grid,
    /// All apps and search dedupe against the installed catalog; all twenty
    /// are pinned and none is running. "Photos" stays the catalog's New entry.
    #[must_use]
    pub fn fixture_pinned_many() -> Self {
        let mut state = Self::default();
        let apps = Self::fixture_catalog()
            .entries
            .into_iter()
            .map(|entry| AppEntry {
                id: entry.id,
                name: entry.name,
                pinned: true,
                running: false,
                foreground: false,
                windows: Vec::new(),
                icon: entry.icon,
            })
            .collect();
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }
}

impl BarTray {
    /// The deterministic playing-media fixture shared by the panel scenes and
    /// tests.
    ///
    /// It carries a fixed track, position and duration with no artwork and
    /// performs no disk, network or OS read. [`Self::fixture`] keeps
    /// [`MediaSnapshot::empty`] so the default control centre still shows its
    /// honest nothing-playing state.
    #[must_use]
    pub fn fixture_media() -> MediaSnapshot {
        MediaSnapshot {
            title: String::from("Headless Fixture"),
            artist: String::from("Openotch Scene"),
            playing: true,
            position_secs: 46,
            duration_secs: 180,
            available: true,
            artwork: None,
        }
    }

    /// The playing fixture with deterministic 32 x 32 pink-violet artwork.
    ///
    /// The pixel buffer is generated here, never read from disk; scenes and
    /// tests upload it through [`BarTray::apply_media`] exactly like a live
    /// platform snapshot.
    #[must_use]
    pub fn fixture_media_with_art() -> MediaSnapshot {
        let (width, height, rgba, accent) = media_art_fixture_rgba();
        let mut media = Self::fixture_media();
        media.artwork = Some(Artwork {
            width,
            height,
            rgba,
            accent,
        });
        media
    }

    /// The deterministic Wi-Fi fixture: connected, saved, open and secured rows.
    ///
    /// Synthetic generic names only: HomeNet is connected and saved, Office 5G
    /// and Guest Open are saved (secured and open), Cafe Secure is unsaved
    /// WPA2-PSK with the inline password join, Neighbour Secure is unsaved other
    /// auth that redirects to Windows Settings, and Library Wi-Fi is unsaved
    /// open. Six rows prove the five-row viewport scrolls.
    #[must_use]
    pub fn fixture_wifi() -> WifiSnapshot {
        WifiSnapshot {
            available: true,
            connected: Some(WifiConnection {
                ssid: String::from("HomeNet"),
                signal: Some(88),
            }),
            networks: vec![
                wifi_network(
                    "HomeNet",
                    true,
                    WifiSecurity::Wpa2Psk,
                    true,
                    Some(88),
                    Some("HomeNet"),
                ),
                wifi_network(
                    "Office 5G",
                    true,
                    WifiSecurity::Wpa2Psk,
                    false,
                    Some(64),
                    Some("Office 5G"),
                ),
                wifi_network(
                    "Guest Open",
                    true,
                    WifiSecurity::Open,
                    false,
                    Some(52),
                    Some("Guest Open"),
                ),
                wifi_network(
                    "Cafe Secure",
                    false,
                    WifiSecurity::Wpa2Psk,
                    false,
                    Some(46),
                    None,
                ),
                wifi_network(
                    "Neighbour Secure",
                    false,
                    WifiSecurity::Other,
                    false,
                    Some(30),
                    None,
                ),
                wifi_network(
                    "Library Wi-Fi",
                    false,
                    WifiSecurity::Open,
                    false,
                    Some(22),
                    None,
                ),
            ],
            reason: None,
            issue: None,
            connecting: None,
        }
    }

    /// A successful scan with no networks in range.
    #[must_use]
    pub fn fixture_wifi_empty() -> WifiSnapshot {
        WifiSnapshot {
            available: true,
            connected: None,
            networks: Vec::new(),
            reason: None,
            issue: None,
            connecting: None,
        }
    }

    /// A Wi-Fi snapshot reporting one explicit issue with no network list.
    #[must_use]
    pub fn fixture_wifi_issue(issue: WifiIssue) -> WifiSnapshot {
        WifiSnapshot::with_issue(issue)
    }

    /// A Wi-Fi snapshot reporting that Windows refused or could not scan.
    #[must_use]
    pub fn fixture_wifi_unavailable(reason: &str) -> WifiSnapshot {
        WifiSnapshot::unavailable(reason)
    }

    /// The deterministic Bluetooth fixture: one merged connected audio device
    /// with battery and one paired non-audio device without a reported battery.
    ///
    /// Synthetic names only. Rockerz 650 Pro is a classic+LE merged music
    /// device connected at 20% with its audio-link second line so the row
    /// proves the reported percentage and the audio detail; Travel Mouse is a
    /// paired LE mouse with `None` so the same page proves no percentage is
    /// invented when Windows reports none. The audio action is honestly
    /// unsupported by the current backend, so the card shows the limitation
    /// copy plus the Bluetooth settings link. Two rows keep the page inside
    /// the 472 pt room at 100%.
    #[must_use]
    pub fn fixture_bluetooth() -> BluetoothSnapshot {
        BluetoothSnapshot {
            available: true,
            devices: vec![
                BluetoothDevice {
                    id: String::from("bt-rockerz-650-pro"),
                    address: String::from("AA:BB:CC:DD:EE:01"),
                    name: String::from("Rockerz 650 Pro"),
                    connected: true,
                    paired: true,
                    transport: BluetoothTransport::Dual,
                    audio_role: BluetoothAudioRole::Music,
                    audio_status: BluetoothAudioStatus::Connected,
                    second_line: BluetoothSecondLine::ConnectedAudio(String::from("audio/music")),
                    battery_percent: Some(20),
                },
                BluetoothDevice {
                    id: String::from("bt-travel-mouse"),
                    address: String::from("AA:BB:CC:DD:EE:02"),
                    name: String::from("Travel Mouse"),
                    connected: false,
                    paired: true,
                    transport: BluetoothTransport::LowEnergy,
                    audio_role: BluetoothAudioRole::NotAudio,
                    audio_status: BluetoothAudioStatus::NotAudio,
                    second_line: BluetoothSecondLine::Paired,
                    battery_percent: None,
                },
            ],
            reason: None,
            audio_control_supported: false,
        }
    }

    /// A successful scan with no paired Bluetooth devices.
    #[must_use]
    pub fn fixture_bluetooth_empty() -> BluetoothSnapshot {
        BluetoothSnapshot {
            available: true,
            devices: Vec::new(),
            reason: None,
            audio_control_supported: false,
        }
    }

    /// A Bluetooth snapshot reporting that Windows refused or could not scan.
    #[must_use]
    pub fn fixture_bluetooth_unavailable(reason: &str) -> BluetoothSnapshot {
        BluetoothSnapshot::unavailable(reason)
    }

    /// Three synthetic hidden tray icons with no icon pixels.
    ///
    /// The snapshots never contain a copied or invented app logo: every tile
    /// exercises the neutral monogram plate fallback.
    #[must_use]
    pub fn fixture_tray_overflow() -> TrayOverflowSnapshot {
        TrayOverflowSnapshot::ready(vec![
            TrayIcon {
                id: 501,
                name: String::from("USB eject"),
                tooltip: Some(String::from("Safely remove hardware")),
                icon: None,
            },
            TrayIcon {
                id: 502,
                name: String::from("Docker"),
                tooltip: Some(String::from("Docker Desktop")),
                icon: None,
            },
            TrayIcon {
                id: 503,
                name: String::from("Background sync"),
                tooltip: None,
                icon: None,
            },
        ])
    }

    /// Eight synthetic hidden tray icons for the single-row strip scene.
    ///
    /// Every tile uses the neutral monogram plate fallback; no copied or
    /// invented app logo is included.
    #[must_use]
    pub fn fixture_tray_overflow_many() -> TrayOverflowSnapshot {
        let names = [
            ("USB eject", Some("Safely remove hardware")),
            ("Docker", Some("Docker Desktop")),
            ("Background sync", None),
            ("OneDrive", Some("OneDrive - Personal")),
            ("Steam", Some("Steam")),
            ("Spotify", Some("Spotify")),
            ("Discord", Some("Discord")),
            ("NVIDIA", Some("NVIDIA Settings")),
        ];
        TrayOverflowSnapshot::ready(
            names
                .into_iter()
                .enumerate()
                .map(|(index, (name, tooltip))| TrayIcon {
                    id: 501 + index as u64,
                    name: String::from(name),
                    tooltip: tooltip.map(String::from),
                    icon: None,
                })
                .collect(),
        )
    }

    /// A ready hidden-icon snapshot with no icons for the empty caption scene.
    #[must_use]
    pub fn fixture_tray_overflow_empty() -> TrayOverflowSnapshot {
        TrayOverflowSnapshot::ready(Vec::new())
    }

    /// The honest foreign-shell unavailable snapshot.
    #[must_use]
    pub fn fixture_tray_overflow_unavailable(reason: &str) -> TrayOverflowSnapshot {
        TrayOverflowSnapshot::unavailable(reason)
    }

    /// Two synthetic removable drives for the tray-overflow flyout scenes.
    #[must_use]
    pub fn fixture_removable() -> RemovableSnapshot {
        RemovableSnapshot::ready(vec![
            RemovableDrive {
                id: 701,
                mount: String::from("E:"),
                label: String::from("USB Drive"),
            },
            RemovableDrive {
                id: 702,
                mount: String::from("F:"),
                label: String::from("Backup Disk"),
            },
        ])
    }

    /// An honest unavailable removable-drive snapshot.
    #[must_use]
    pub fn fixture_removable_unavailable(reason: &str) -> RemovableSnapshot {
        RemovableSnapshot::unavailable(reason)
    }

    /// The deterministic fixture shared by the four headless scenes.
    #[must_use]
    pub fn fixture() -> Self {
        Self {
            radios: RadioSnapshot {
                wifi: Some(true),
                bluetooth: Some(true),
                reason: None,
            },
            audio: AudioSnapshot {
                volume_percent: 62,
                muted: false,
                available: true,
                output_name: Some(String::from("Speakers")),
            },
            brightness: BrightnessSnapshot {
                percent: Some(74),
                supported: true,
                reason: None,
            },
            system: SystemState {
                snapshot: SystemSnapshot {
                    cpu_percent: 12.0,
                    memory_used_bytes: 0,
                    memory_total_bytes: 0,
                    battery_percent: Some(87),
                    charging: Some(true),
                },
                ..SystemState::default()
            },
            network: openotch_platform::network::NetworkSnapshot::connected("Ethernet"),
            wifi: Self::fixture_wifi(),
            bluetooth: Self::fixture_bluetooth(),
            notifications: NotificationSnapshot {
                access: NotificationAccess::Allowed,
                items: vec![
                    fixture_notification(
                        2,
                        "Design review",
                        "Weekly review starts in 10 minutes",
                        41,
                    ),
                    fixture_notification(1, "Downloads", "Windows Terminal finished copying", 8),
                ],
                reason: None,
            },
            ..Self::default()
        }
    }

    /// Six allowed notifications newest first with created times relative to
    /// the deterministic fixture clock.
    ///
    /// The clock labels stay consistent with the fixture's 9:41 base, and the
    /// age fields exercise the relative-time input without reading a clock.
    #[must_use]
    pub fn fixture_notifications_many() -> NotificationSnapshot {
        let now = FIXTURE_NOW_UNIX_SECS;
        let rows: [(u32, &str, &str, &str, u64, u8, u8); 6] = [
            (
                201,
                "Design review",
                "Weekly review starts in 10 minutes",
                "",
                30,
                9,
                40,
            ),
            (
                202,
                "Downloads",
                "Windows Terminal finished copying",
                "3 files saved to Projects",
                5 * 60,
                9,
                36,
            ),
            (
                203,
                "Media Player",
                "Now playing",
                "Headless Fixture - Openotch Scene",
                14 * 60,
                9,
                27,
            ),
            (
                204,
                "Calendar",
                "Standup in 15 minutes",
                "Design review room",
                42 * 60,
                8,
                59,
            ),
            (
                205,
                "Settings",
                "Restart to finish updates",
                "",
                2 * 3_600 + 10 * 60,
                7,
                31,
            ),
            (
                206,
                "Mail",
                "Weekly digest",
                "5 new messages in Inbox",
                3 * 3_600 + 25 * 60,
                6,
                16,
            ),
        ];
        NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: rows
                .iter()
                .map(
                    |&(id, app, title, detail, age_secs, clock_hour, clock_minute)| {
                        NotificationItem {
                            id,
                            app_id: String::from(app),
                            app_name: String::from(app),
                            title: String::from(title),
                            detail: String::from(detail),
                            created_unix_secs: now.saturating_sub(age_secs),
                            age_secs,
                            clock_hour,
                            clock_minute,
                            icon: None,
                        }
                    },
                )
                .collect(),
            reason: None,
        }
    }

    /// An allowed listener with no current notifications.
    #[must_use]
    pub fn fixture_notifications_empty() -> NotificationSnapshot {
        NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: Vec::new(),
            reason: None,
        }
    }

    /// A denied listener with its actionable Windows reason and no rows.
    #[must_use]
    pub fn fixture_notifications_denied() -> NotificationSnapshot {
        NotificationSnapshot {
            access: NotificationAccess::Denied,
            items: Vec::new(),
            reason: Some(String::from(
                "Windows denied notification access. Allow Openotch in Settings > Privacy & security > Notifications.",
            )),
        }
    }
}

/// One deterministic Wi-Fi network row.
fn wifi_network(
    ssid: &str,
    saved: bool,
    security: WifiSecurity,
    connected: bool,
    signal: Option<u8>,
    profile: Option<&str>,
) -> WifiNetwork {
    WifiNetwork {
        ssid: String::from(ssid),
        saved,
        security,
        connected,
        signal,
        profile: profile.map(String::from),
    }
}

/// One packaged fixture catalog entry.
fn catalog_aumid(name: &str, aumid: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    CatalogEntry {
        id: AppId::new(format!("shell:AppsFolder\\{aumid}")),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Aumid(String::from(aumid)),
        icon: Some(icon.clone()),
    }
}

/// One executable fixture catalog entry.
fn catalog_exe(name: &str, path: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    CatalogEntry {
        id: AppId::new(path.to_lowercase()),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Exe(std::path::PathBuf::from(path)),
        icon: Some(icon.clone()),
    }
}

/// One shortcut fallback fixture catalog entry.
fn catalog_shortcut(name: &str, path: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    let lower = path.to_lowercase();
    CatalogEntry {
        id: AppId::new(format!("lnk:{lower}")),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Shortcut(std::path::PathBuf::from(path)),
        icon: Some(icon.clone()),
    }
}

/// One deterministic toast fixture.
fn fixture_notification(id: u32, app: &str, title: &str, minute: u8) -> NotificationItem {
    NotificationItem {
        id,
        app_id: String::from(app),
        app_name: String::from(app),
        title: String::from(title),
        detail: String::new(),
        created_unix_secs: 0,
        age_secs: 0,
        clock_hour: 9,
        clock_minute: minute,
        icon: None,
    }
}

/// One fixture app.
fn fixture_entry(
    id: &str,
    name: &str,
    pinned: bool,
    foreground: bool,
    windows: &[(i64, &str, bool)],
    icon: Option<IconImage>,
) -> AppEntry {
    AppEntry {
        id: AppId::new(id),
        name: String::from(name),
        pinned,
        running: true,
        foreground,
        windows: windows
            .iter()
            .map(|&(hwnd, title, minimized)| AppWindow {
                hwnd,
                title: String::from(title),
                monitor: String::from(r"\\.\display1"),
                minimized,
            })
            .collect(),
        icon,
    }
}

/// Generate the deterministic 32 x 32 album art: a pink-to-violet diagonal
/// gradient with a soft light disc.
fn media_art_fixture_rgba() -> (u32, u32, Arc<[u8]>, [u8; 3]) {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let t = (x + y) as f32 / (2.0 * (SIZE - 1) as f32);
            let mut r = art_lerp(0xF2, 0x7B, t);
            let mut g = art_lerp(0x6A, 0x5C, t);
            let mut b = art_lerp(0xA8, 0xF0, t);
            let dx = x as f32 - 15.0;
            let dy = y as f32 - 13.0;
            let distance = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - distance / 13.0).clamp(0.0, 1.0);
            let lift = glow * glow * 50.0;
            r = (r + lift).clamp(0.0, 255.0);
            g = (g + lift).clamp(0.0, 255.0);
            b = (b + lift).clamp(0.0, 255.0);
            rgba.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
        }
    }
    (SIZE, SIZE, Arc::from(rgba), [0xE8, 0x6A, 0xC8])
}

/// Linear interpolation between two 8-bit channel values.
fn art_lerp(from: u8, to: u8, t: f32) -> f32 {
    f32::from(from) + (f32::from(to) - f32::from(from)) * t
}
