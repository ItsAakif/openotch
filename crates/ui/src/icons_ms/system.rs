//! Material Symbols Rounded: system status, connectivity and controls.
//!
//! Extracted from Google Material Symbols Rounded
//! (`google/material-design-icons`, commit
//! `10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7`, Apache-2.0) and AOSP SystemUI
//! `ic_hotspot` (`aosp-mirror/platform_frameworks_base`, commit
//! `ad29e938d4976913a62f9c01713583e5b4c278b2`, Apache-2.0). Bodies paint with
//! `currentColor`; see `app/THIRD_PARTY_NOTICES.md`.

use rune::Icon;

/// Wi-Fi signal: Material `wifi`.
pub const WIFI: Icon = Icon::svg(
    "openotch-ms-wifi",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M480-120q-42 0-71-29t-29-71q0-42 29-71t71-29q42 0 71 29t29 71q0 42-29 71t-71 29Zm0-440q75 0 142.5 24T745-470q20 15 20.5 39.5T748-388q-17 17-42 17.5T661-384q-38-26-84-41t-97-15q-51 0-97 15t-84 41q-20 14-45 13t-42-18q-17-18-17-42.5t20-39.5q55-42 122.5-65.5T480-560Zm0-240q125 0 235.5 41T914-643q20 17 21 42t-17 43q-17 17-42 17.5T831-556q-72-59-161.5-91.5T480-680q-100 0-189.5 32.5T129-556q-20 16-45 15.5T42-558q-18-18-17-43t21-42q88-75 198.5-116T480-800Z"/></svg>"#,
);

/// Wi-Fi signal on state: Material `network_wifi` (the solid fan).
///
/// The pinned `wifi` fill1 file is byte-identical to its fill0 file, so the on
/// state uses `network_wifi` instead and stays distinct from the three-arc
/// [`WIFI`] outline.
pub const WIFI_FILLED: Icon = Icon::svg(
    "openotch-ms-network_wifi",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M174-540q67-48 145-74t161-26q83 0 161 26t145 74l58-58q-79-60-172-91t-192-31q-99 0-192 31t-172 91l58 58Zm249 363L61-539q-12-12-18-27t-6-30q0-17 7-32.5T65-656q82-71 195-107.5T480-800q107 0 220 36.5T895-656q14 12 21 27.5t7 32.5q0 15-6 30t-18 27L537-177q-12 12-27 18t-30 6q-15 0-30-6t-27-18Z"/></svg>"#,
);

/// Wi-Fi off: Material `wifi_off`.
pub const WIFI_OFF: Icon = Icon::svg(
    "openotch-ms-wifi_off",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M762-84 414-434q-31 7-59.5 19T301-386q-21 14-46.5 14.5T212-389q-18-18-16.5-43.5T217-473q23-17 48.5-31t52.5-26l-90-90q-26 14-50.5 29.5T130-557q-20 16-45.5 16T42-559q-18-18-17-43t21-41q22-18 45-34.5t49-30.5l-56-56q-11-11-11-28t11-28q11-11 28-11t28 11l679 679q12 12 12 28.5T819-84q-12 11-28.5 11.5T762-84Zm-282-36q-42 0-71-29.5T380-220q0-42 29-71t71-29q42 0 71 29t29 71q0 41-29 70.5T480-120Zm273-275q-16 16-37.5 15.5T678-396l-10-10-10-10-96-96q-13-13-5-27t28-9q45 11 85.5 31t75.5 47q18 14 20.5 36.5T753-395Zm165-164q-17 18-42 18.5T831-556q-72-59-161.5-91.5T480-680q-21 0-40.5 1.5T400-674q-25 4-45-10.5T331-724q-4-25 11-45t40-24q24-4 48.5-5.5T480-800q125 0 235.5 41.5T914-644q20 17 21 42t-17 43Z"/></svg>"#,
);

/// Ethernet connection: Material `settings_ethernet`.
pub const ETHERNET: Icon = Icon::svg(
    "openotch-ms-settings_ethernet",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M806-480 652-636q-11-11-11.5-27.5T652-692q11-11 28-11t28 11l184 184q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L708-268q-11 11-27.5 11.5T652-268q-11-11-11-28t11-28l154-156Zm-652 0 154 156q11 11 11.5 27.5T308-268q-11 11-28 11t-28-11L68-452q-6-6-8.5-13T57-480q0-8 2.5-15t8.5-13l184-184q11-11 27.5-11.5T308-692q11 11 11 28t-11 28L154-480Zm166 40q-17 0-28.5-11.5T280-480q0-17 11.5-28.5T320-520q17 0 28.5 11.5T360-480q0 17-11.5 28.5T320-440Zm160 0q-17 0-28.5-11.5T440-480q0-17 11.5-28.5T480-520q17 0 28.5 11.5T520-480q0 17-11.5 28.5T480-440Zm160 0q-17 0-28.5-11.5T600-480q0-17 11.5-28.5T640-520q17 0 28.5 11.5T680-480q0 17-11.5 28.5T640-440Z"/></svg>"#,
);

/// Hotspot: AOSP SystemUI `ic_hotspot` (Copyright (C) 2017 AOSP, Apache-2.0; 24 grid).
pub const HOTSPOT: Icon = Icon {
    name: "openotch-aosp-ic_hotspot",
    view: 24.0,
    body: r#"<path fill="currentColor" d="M12,7c-3.31,0 -6,2.69 -6,6 0,1.66 0.68,3.15 1.76,4.24l1.42,-1.42C8.45,15.1 8,14.11 8,13c0,-2.21 1.79,-4 4,-4s4,1.79 4,4c0,1.11 -0.45,2.1 -1.18,2.82l1.42,1.42C17.32,16.15 18,14.66 18,13c0,-3.31 -2.69,-6 -6,-6zM12,3C6.48,3 2,7.48 2,13c0,2.76 1.12,5.26 2.93,7.07l1.41,-1.41C4.9,17.21 4,15.21 4,13c0,-4.42 3.58,-8 8,-8s8,3.58 8,8c0,2.21 -0.9,4.2 -2.35,5.65l1.41,1.41C20.88,18.26 22,15.76 22,13c0,-5.52 -4.48,-10 -10,-10zM12,11c-1.1,0 -2,0.9 -2,2 0,0.55 0.23,1.05 0.59,1.41 0.36,0.36 0.86,0.59 1.41,0.59s1.05,-0.23 1.41,-0.59c0.36,-0.36 0.59,-0.86 0.59,-1.41 0,-1.1 -0.9,-2 -2,-2z"/>"#,
};

/// Bluetooth: Material `bluetooth`.
pub const BLUETOOTH: Icon = Icon::svg(
    "openotch-ms-bluetooth",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M440-137v-247L284-228q-11 11-28 11t-28-11q-11-11-11-28t11-28l196-196-196-196q-11-11-11-28t11-28q11-11 28-11t28 11l156 156v-247q0-18 12-29.5t28-11.5q8 0 15 3t13 9l172 172q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L536-480l144 144q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L508-108q-6 6-13 9t-15 3q-16 0-28-11.5T440-137Zm80-439 76-76-76-74v150Zm0 342 76-74-76-76v150Z"/></svg>"#,
);

/// Bluetooth on state: Material `bluetooth_connected`.
///
/// The pinned `bluetooth` fill1 file is byte-identical to its fill0 file, so
/// the on state uses `bluetooth_connected` (the rune flanked by two dots) and
/// stays distinct from the [`BLUETOOTH`] outline.
pub const BLUETOOTH_FILLED: Icon = Icon::svg(
    "openotch-ms-bluetooth_connected",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M200-420q-25 0-42.5-17.5T140-480q0-25 17.5-42.5T200-540q25 0 42.5 17.5T260-480q0 25-17.5 42.5T200-420Zm560 0q-25 0-42.5-17.5T700-480q0-25 17.5-42.5T760-540q25 0 42.5 17.5T820-480q0 25-17.5 42.5T760-420ZM440-137v-247L284-228q-11 11-28 11t-28-11q-11-11-11-28t11-28l196-196-196-196q-11-11-11-28t11-28q11-11 28-11t28 11l156 156v-247q0-18 12-29.5t28-11.5q8 0 15 3t13 9l172 172q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L536-480l144 144q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L508-108q-6 6-13 9t-15 3q-16 0-28-11.5T440-137Zm80-439 76-76-76-74v150Zm0 342 76-74-76-76v150Z"/></svg>"#,
);

/// Battery charge: Material `battery_android_full`.
pub const BATTERY: Icon = Icon::svg(
    "openotch-ms-battery_android_full",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M160-210q-33 0-56.5-23.5T80-290v-380q0-33 23.5-56.5T160-750h560q33 0 56.5 23.5T800-670v90h20q25 0 42.5 17.5T880-520v80q0 26-17.5 43T820-380h-20v90q0 33-23.5 56.5T720-210H160Z"/></svg>"#,
);

/// Battery charging: Material `battery_android_bolt`.
pub const BATTERY_CHARGING: Icon = Icon::svg(
    "openotch-ms-battery_android_bolt",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="m417-450-25 112q-2 8 5 11t12-2l147-147q10-10 5-22t-19-12h-79l25-112q2-8-5-11t-12 2L324-484q-10 10-5 22t19 12h79ZM160-290h560v-380H160v380Zm0 80q-33 0-56.5-23.5T80-290v-380q0-33 23.5-56.5T160-750h560q33 0 56.5 23.5T800-670v90h20q25 0 42.5 17.5T880-520v80q0 26-17.5 43T820-380h-20v90q0 33-23.5 56.5T720-210H160Zm0-80v-380 380Z"/></svg>"#,
);

/// Battery alert: Material `battery_android_alert`.
pub const BATTERY_ALERT: Icon = Icon::svg(
    "openotch-ms-battery_android_alert",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M440-330q17 0 28.5-11.5T480-370q0-17-11.5-28.5T440-410q-17 0-28.5 11.5T400-370q0 17 11.5 28.5T440-330Zm0-300q-17 0-28.5 11.5T400-590v80q0 17 11.5 28.5T440-470q17 0 28.5-11.5T480-510v-80q0-17-11.5-28.5T440-630ZM160-290h560v-380H160v380Zm0 80q-33 0-56.5-23.5T80-290v-380q0-33 23.5-56.5T160-750h560q33 0 56.5 23.5T800-670v90h20q25 0 42.5 17.5T880-520v80q0 26-17.5 43T820-380h-20v90q0 33-23.5 56.5T720-210H160Zm0-80v-380 380Z"/></svg>"#,
);

/// Battery level unknown: Material `battery_android_question`.
pub const BATTERY_UNKNOWN: Icon = Icon::svg(
    "openotch-ms-battery_android_question",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M440-330q13 0 22-9t9-22q0-13-9-22.5t-22-9.5q-13 0-22.5 9.5T408-361q0 13 9.5 22t22.5 9Zm1-258q17 0 28.5 9t11.5 27q0 10-5 20t-21 24q-20 19-27.5 31.5T418-446q-1 9 5 15t15 7q10 1 17-5.5t9-16.5q2-11 7-19.5t16-19.5q23-22 31-36.5t8-30.5q0-36-25-57t-61-21q-26 0-46 11.5T362-586q-4 7-1.5 15t10.5 12q8 5 17.5 1.5T404-569q7-9 16-14t21-5ZM160-290h560v-380H160v380Zm0 80q-33 0-56.5-23.5T80-290v-380q0-33 23.5-56.5T160-750h560q33 0 56.5 23.5T800-670v90h20q25 0 42.5 17.5T880-520v80q0 26-17.5 43T820-380h-20v90q0 33-23.5 56.5T720-210H160Zm0-80v-380 380Z"/></svg>"#,
);

/// Volume up: Material `volume_up`.
pub const VOLUME_UP: Icon = Icon::svg(
    "openotch-ms-volume_up",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M760-481q0-83-44-151.5T598-735q-15-7-22-21.5t-2-29.5q6-16 21.5-23t31.5 0q97 43 155 131.5T840-481q0 108-58 196.5T627-153q-16 7-31.5 0T574-176q-5-15 2-29.5t22-21.5q74-34 118-102.5T760-481ZM280-360H160q-17 0-28.5-11.5T120-400v-160q0-17 11.5-28.5T160-600h120l132-132q19-19 43.5-8.5T480-703v446q0 27-24.5 37.5T412-228L280-360Zm380-120q0 42-19 79.5T591-339q-10 6-20.5.5T560-356v-250q0-12 10.5-17.5t20.5.5q31 25 50 63t19 80ZM400-606l-86 86H200v80h114l86 86v-252ZM300-480Z"/></svg>"#,
);

/// Volume up on state: Material `volume_up` fill1.
pub const VOLUME_UP_FILLED: Icon = Icon::svg(
    "openotch-ms-volume_up-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M760-481q0-83-44-151.5T598-735q-15-7-22-21.5t-2-29.5q6-16 21.5-23t31.5 0q97 43 155 131.5T840-481q0 108-58 196.5T627-153q-16 7-31.5 0T574-176q-5-15 2-29.5t22-21.5q74-34 118-102.5T760-481ZM280-360H160q-17 0-28.5-11.5T120-400v-160q0-17 11.5-28.5T160-600h120l132-132q19-19 43.5-8.5T480-703v446q0 27-24.5 37.5T412-228L280-360Zm380-120q0 42-19 79.5T591-339q-10 6-20.5.5T560-356v-250q0-12 10.5-17.5t20.5.5q31 25 50 63t19 80Z"/></svg>"#,
);

/// Volume down: Material `volume_down`.
pub const VOLUME_DOWN: Icon = Icon::svg(
    "openotch-ms-volume_down",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M360-360H240q-17 0-28.5-11.5T200-400v-160q0-17 11.5-28.5T240-600h120l132-132q19-19 43.5-8.5T560-703v446q0 27-24.5 37.5T492-228L360-360Zm380-120q0 42-19 79.5T671-339q-10 6-20.5.5T640-356v-250q0-12 10.5-17.5t20.5.5q31 25 50 63t19 80ZM480-606l-86 86H280v80h114l86 86v-252ZM380-480Z"/></svg>"#,
);

/// Volume down on state: Material `volume_down` fill1.
pub const VOLUME_DOWN_FILLED: Icon = Icon::svg(
    "openotch-ms-volume_down-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M360-360H240q-17 0-28.5-11.5T200-400v-160q0-17 11.5-28.5T240-600h120l132-132q19-19 43.5-8.5T560-703v446q0 27-24.5 37.5T492-228L360-360Zm380-120q0 42-19 79.5T671-339q-10 6-20.5.5T640-356v-250q0-12 10.5-17.5t20.5.5q31 25 50 63t19 80Z"/></svg>"#,
);

/// Muted volume: Material `volume_off`.
pub const MUTE: Icon = Icon::svg(
    "openotch-ms-volume_off",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M671-177q-11 7-22 13t-23 11q-15 7-30.5 0T574-176q-6-15 1.5-29.5T598-227q7-3 13-6.5t12-7.5L480-368v111q0 27-24.5 37.5T412-228L280-360H160q-17 0-28.5-11.5T120-400v-160q0-17 11.5-28.5T160-600h88L84-764q-11-11-11-28t11-28q11-11 28-11t28 11l680 680q11 11 11 28t-11 28q-11 11-28 11t-28-11l-93-93Zm89-304q0-83-44-151.5T598-735q-15-7-22-21.5t-2-29.5q6-16 21.5-23t31.5 0q97 43 155 131t58 197q0 33-6 65.5T817-353q-8 22-24.5 27.5t-30.5.5q-14-5-22.5-18t-.5-30q11-26 16-52.5t5-55.5ZM591-623q33 21 51 63t18 80v10q0 5-1 10-2 13-14 17t-22-6l-51-51q-6-6-9-13.5t-3-15.5v-77q0-12 10.5-17.5t20.5.5Zm-201-59q-6-6-6-14t6-14l22-22q19-19 43.5-8.5T480-703v63q0 14-12 19t-22-5l-56-56Zm10 328v-94l-72-72H200v80h114l86 86Zm-36-130Z"/></svg>"#,
);

/// Muted volume on state: Material `volume_off` fill1.
pub const MUTE_FILLED: Icon = Icon::svg(
    "openotch-ms-volume_off-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M671-177q-11 7-22 13t-23 11q-15 7-30.5 0T574-176q-6-15 1.5-29.5T598-227q7-3 13-6.5t12-7.5L480-368v111q0 27-24.5 37.5T412-228L280-360H160q-17 0-28.5-11.5T120-400v-160q0-17 11.5-28.5T160-600h88L84-764q-11-11-11-28t11-28q11-11 28-11t28 11l680 680q11 11 11 28t-11 28q-11 11-28 11t-28-11l-93-93Zm89-304q0-83-44-151.5T598-735q-15-7-22-21.5t-2-29.5q6-16 21.5-23t31.5 0q97 43 155 131t58 197q0 33-6 65.5T817-353q-8 22-24.5 27.5t-30.5.5q-14-5-22.5-18t-.5-30q11-26 16-52.5t5-55.5ZM591-623q33 21 51 63t18 80v10q0 5-1 10-2 13-14 17t-22-6l-51-51q-6-6-9-13.5t-3-15.5v-77q0-12 10.5-17.5t20.5.5Zm-201-59q-6-6-6-14t6-14l22-22q19-19 43.5-8.5T480-703v63q0 14-12 19t-22-5l-56-56Z"/></svg>"#,
);

/// Notifications bell: Material `notifications`.
pub const BELL: Icon = Icon::svg(
    "openotch-ms-notifications",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M200-200q-17 0-28.5-11.5T160-240q0-17 11.5-28.5T200-280h40v-280q0-83 50-147.5T420-792v-28q0-25 17.5-42.5T480-880q25 0 42.5 17.5T540-820v28q80 20 130 84.5T720-560v280h40q17 0 28.5 11.5T800-240q0 17-11.5 28.5T760-200H200Zm280-300Zm0 420q-33 0-56.5-23.5T400-160h160q0 33-23.5 56.5T480-80ZM320-280h320v-280q0-66-47-113t-113-47q-66 0-113 47t-47 113v280Z"/></svg>"#,
);

/// Notifications on state: Material `notifications_active` (spec 4.3 maps notifications_active to BELL_FILLED).
pub const BELL_FILLED: Icon = Icon::svg(
    "openotch-ms-notifications_active",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M200-200q-17 0-28.5-11.5T160-240q0-17 11.5-28.5T200-280h40v-280q0-83 50-147.5T420-792v-28q0-25 17.5-42.5T480-880q25 0 42.5 17.5T540-820v28q80 20 130 84.5T720-560v280h40q17 0 28.5 11.5T800-240q0 17-11.5 28.5T760-200H200Zm280-300Zm0 420q-33 0-56.5-23.5T400-160h160q0 33-23.5 56.5T480-80ZM320-280h320v-280q0-66-47-113t-113-47q-66 0-113 47t-47 113v280ZM120-560q-17 0-28.5-13T82-603q8-75 42-139.5T211-855q13-11 29.5-10t26.5 15q10 14 8 30t-15 28q-39 37-64 86t-33 106q-2 17-14 28.5T120-560Zm720 0q-17 0-29-11.5T797-600q-8-57-33-106t-64-86q-13-12-15-28t8-30q10-14 26.5-15t29.5 10q53 48 87 112.5T878-603q2 17-9.5 30T840-560Z"/></svg>"#,
);

/// Notifications off: Material `notifications_off`.
pub const BELL_OFF: Icon = Icon::svg(
    "openotch-ms-notifications_off",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M646-200H200q-17 0-28.5-11.5T160-240q0-17 11.5-28.5T200-280h40v-280q0-33 8.5-65t25.5-61l60 60q-7 16-10.5 32.5T320-560v280h248L84-764q-11-11-11-28t11-28q11-11 28-11t28 11l680 680q11 11 11.5 27.5T820-84q-11 11-28 11t-28-11L646-200ZM540-792q80 20 130 84.5T720-560v110q0 20-12.5 30T680-410q-15 0-27.5-10.5T640-451v-109q0-66-47-113t-113-47q-16 0-34 4t-32 10q-17 7-33.5 3T355-722q-8-13-5.5-27.5T365-771q13-7 27-12t28-9v-28q0-25 17.5-42.5T480-880q25 0 42.5 17.5T540-820v28Zm-96 388Zm36 324q-30 0-53.5-16.5T403-141q0-8 6.5-13.5T424-160h112q8 0 14.5 5.5T557-141q0 28-23.5 44.5T480-80Zm33-481Z"/></svg>"#,
);

/// Bedtime crescent moon: Material `bedtime`.
pub const MOON: Icon = Icon::svg(
    "openotch-ms-bedtime",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M524-40q-84 0-157.5-32t-128-86.5Q184-213 152-286.5T120-444q0-128 72-232t193-146q22-8 41 5.5t18 36.5q-3 85 27 162t90 137q60 60 137 90t162 27q26-1 38.5 17.5T903-305q-44 120-147.5 192.5T524-40Zm0-80q88 0 163-44t118-121q-86-8-163-43.5T504-425q-61-61-97-138t-43-163q-77 43-120.5 118.5T200-444q0 135 94.5 229.5T524-120Zm-20-305Z"/></svg>"#,
);

/// Bedtime crescent moon on state: Material `bedtime` fill1.
pub const MOON_FILLED: Icon = Icon::svg(
    "openotch-ms-bedtime-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M524-40q-84 0-157.5-32t-128-86.5Q184-213 152-286.5T120-444q0-128 72-232t193-146q22-8 41 5.5t18 36.5q-3 85 27 162t90 137q60 60 137 90t162 27q26-1 38.5 17.5T903-305q-44 120-147.5 192.5T524-40Z"/></svg>"#,
);

/// Display brightness sun: Material `brightness_high`.
pub const SUN: Icon = Icon::svg(
    "openotch-ms-brightness_high",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M346-160H240q-33 0-56.5-23.5T160-240v-106l-77-78q-11-12-17-26.5T60-480q0-15 6-29.5T83-536l77-78v-106q0-33 23.5-56.5T240-800h106l78-77q12-11 26.5-17t29.5-6q15 0 29.5 6t26.5 17l78 77h106q33 0 56.5 23.5T800-720v106l77 78q11 12 17 26.5t6 29.5q0 15-6 29.5T877-424l-77 78v106q0 33-23.5 56.5T720-160H614l-78 77q-12 11-26.5 17T480-60q-15 0-29.5-6T424-83l-78-77Zm134-120q83 0 141.5-58.5T680-480q0-83-58.5-141.5T480-680q-83 0-141.5 58.5T280-480q0 83 58.5 141.5T480-280Zm0-200ZM380-240l100 100 100-100h140v-140l100-100-100-100v-140H580L480-820 380-720H240v140L140-480l100 100v140h140Zm100-240Z"/></svg>"#,
);

/// Display brightness sun on state: Material `brightness_high` fill1.
pub const SUN_FILLED: Icon = Icon::svg(
    "openotch-ms-brightness_high-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M346-160H240q-33 0-56.5-23.5T160-240v-106l-77-78q-11-12-17-26.5T60-480q0-15 6-29.5T83-536l77-78v-106q0-33 23.5-56.5T240-800h106l78-77q12-11 26.5-17t29.5-6q15 0 29.5 6t26.5 17l78 77h106q33 0 56.5 23.5T800-720v106l77 78q11 12 17 26.5t6 29.5q0 15-6 29.5T877-424l-77 78v106q0 33-23.5 56.5T720-160H614l-78 77q-12 11-26.5 17T480-60q-15 0-29.5-6T424-83l-78-77Zm134-120q83 0 141.5-58.5T680-480q0-83-58.5-141.5T480-680q-83 0-141.5 58.5T280-480q0 83 58.5 141.5T480-280Zm0-80q-50 0-85-35t-35-85q0-50 35-85t85-35q50 0 85 35t35 85q0 50-35 85t-85 35Z"/></svg>"#,
);

/// Night light / focus mode: Material `nightlight`.
pub const FOCUS: Icon = Icon::svg(
    "openotch-ms-nightlight",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M560-80q-83 0-156-31.5T277-197q-54-54-85.5-127T160-480q0-83 31.5-156T277-763q54-54 127-85.5T560-880q35 0 70 7t67 21q12 5 18 15.5t6 21.5q0 9-3.5 17T706-784q-70 55-108 135t-38 169q0 90 37 170t108 134q8 6 11.5 14.5T720-144q0 11-6 21.5T696-107q-32 14-66.5 20.5T560-80Zm0-80h21q10 0 19-2-57-66-88.5-147.5T480-480q0-89 31.5-170.5T600-798q-9-2-19-2h-21q-133 0-226.5 93.5T240-480q0 133 93.5 226.5T560-160Zm-80-320Z"/></svg>"#,
);

/// Night light / focus mode on state: Material `nightlight` fill1.
pub const FOCUS_FILLED: Icon = Icon::svg(
    "openotch-ms-nightlight-fill1",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M560-80q-83 0-156-31.5T277-197q-54-54-85.5-127T160-480q0-83 31.5-156T277-763q54-54 127-85.5T560-880q35 0 70 7t67 21q12 5 18 15.5t6 21.5q0 9-3.5 17T706-784q-70 55-108 135t-38 169q0 90 37 170t108 134q8 6 11.5 14.5T720-144q0 11-6 21.5T696-107q-32 14-66.5 20.5T560-80Z"/></svg>"#,
);

/// Airplane mode: Material `airplanemode_active`.
pub const AIRPLANE: Icon = Icon::svg(
    "openotch-ms-airplanemode_active",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M340-80v-60l80-60v-220L80-320v-80l340-200v-220q0-25 17.5-42.5T480-880q25 0 42.5 17.5T540-820v220l340 200v80L540-420v220l80 60v60l-140-40-140 40Z"/></svg>"#,
);

/// Cast to display: Material `cast`.
pub const CAST: Icon = Icon::svg(
    "openotch-ms-cast",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M480-480Zm400-240v480q0 33-23.5 56.5T800-160H638q-17 0-28.5-11.5T598-200q0-17 11.5-28.5T638-240h162v-480H160v6q0 17-11.5 28.5T120-674q-17 0-28.5-11.5T80-714v-6q0-33 23.5-56.5T160-800h640q33 0 56.5 23.5T880-720ZM320-160q-16 0-28-9.5T277-195q-11-63-56.5-107T112-357q-15-2-23.5-14.5T80-400q0-17 11-28.5t26-9.5q94 12 160.5 79T357-198q2 16-9 27t-28 11Zm160 0q-17 0-28.5-11T438-199q-14-128-104.5-217T115-518q-16-2-25.5-14T80-560q0-17 10.5-29t25.5-10q161 13 274 125t128 273q2 17-9.5 29T480-160Zm-350 0q-21 0-35.5-14.5T80-210q0-21 14.5-35.5T130-260q21 0 35.5 14.5T180-210q0 21-14.5 35.5T130-160Z"/></svg>"#,
);

/// Accessibility: Material `accessibility_new`.
pub const ACCESSIBILITY: Icon = Icon::svg(
    "openotch-ms-accessibility_new",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M480-720q-33 0-56.5-23.5T400-800q0-33 23.5-56.5T480-880q33 0 56.5 23.5T560-800q0 33-23.5 56.5T480-720ZM360-120v-480q-49-4-99-11t-98-18q-17-4-27.5-19t-5.5-32q5-17 21-25t34-4q70 15 145.5 22t149.5 7q74 0 149.5-7T775-709q18-4 34 4t21 25q5 17-5.5 32T797-629q-48 11-98 18t-99 11v480q0 17-11.5 28.5T560-80q-17 0-28.5-11.5T520-120v-200h-80v200q0 17-11.5 28.5T400-80q-17 0-28.5-11.5T360-120Z"/></svg>"#,
);

/// Lock: Material `lock`.
pub const LOCK: Icon = Icon::svg(
    "openotch-ms-lock",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M240-80q-33 0-56.5-23.5T160-160v-400q0-33 23.5-56.5T240-640h40v-80q0-83 58.5-141.5T480-920q83 0 141.5 58.5T680-720v80h40q33 0 56.5 23.5T800-560v400q0 33-23.5 56.5T720-80H240Zm0-80h480v-400H240v400Zm240-120q33 0 56.5-23.5T560-360q0-33-23.5-56.5T480-440q-33 0-56.5 23.5T400-360q0 33 23.5 56.5T480-280ZM360-640h240v-80q0-50-35-85t-85-35q-50 0-85 35t-35 85v80ZM240-160v-400 400Z"/></svg>"#,
);

/// Restart: Material `restart_alt`.
pub const RESTART: Icon = Icon::svg(
    "openotch-ms-restart_alt",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M393-132q-103-29-168-113.5T160-440q0-57 19-108.5t54-94.5q11-12 27-12.5t29 12.5q11 11 11.5 27T290-586q-24 31-37 68t-13 78q0 81 47.5 144.5T410-209q13 4 21.5 15t8.5 24q0 20-14 31.5t-33 6.5Zm174 0q-19 5-33-7t-14-32q0-12 8.5-23t21.5-15q75-24 122.5-87T720-440q0-100-70-170t-170-70h-3l16 16q11 11 11 28t-11 28q-11 11-28 11t-28-11l-84-84q-6-6-8.5-13t-2.5-15q0-8 2.5-15t8.5-13l84-84q11-11 28-11t28 11q11 11 11 28t-11 28l-16 16h3q134 0 227 93t93 227q0 109-65 194T567-132Z"/></svg>"#,
);

/// Power: Material `power_settings_new`.
pub const POWER: Icon = Icon::svg(
    "openotch-ms-power_settings_new",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M440-480v-320q0-17 11.5-28.5T480-840q17 0 28.5 11.5T520-800v320q0 17-11.5 28.5T480-440q-17 0-28.5-11.5T440-480Zm40 360q-74 0-139.5-28.5T226-226q-49-49-77.5-114.5T120-480q0-69 25.5-132.5T217-726q11-12 28-12t29 12q11 11 10 27.5T272-669q-34 38-53 86.5T200-480q0 116 82 198t198 82q117 0 198.5-82T760-480q0-54-19-103.5T687-671q-11-12-11.5-28t10.5-27q12-12 29-12t28 12q47 50 72 113.5T840-480q0 74-28.5 139.5t-77 114.5q-48.5 49-114 77.5T480-120Z"/></svg>"#,
);

/// Settings gear: Material `settings`.
pub const GEAR: Icon = Icon::svg(
    "openotch-ms-settings",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M433-80q-27 0-46.5-18T363-142l-9-66q-13-5-24.5-12T307-235l-62 26q-25 11-50 2t-39-32l-47-82q-14-23-8-49t27-43l53-40q-1-7-1-13.5v-27q0-6.5 1-13.5l-53-40q-21-17-27-43t8-49l47-82q14-23 39-32t50 2l62 26q11-8 23-15t24-12l9-66q4-26 23.5-44t46.5-18h94q27 0 46.5 18t23.5 44l9 66q13 5 24.5 12t22.5 15l62-26q25-11 50-2t39 32l47 82q14 23 8 49t-27 43l-53 40q1 7 1 13.5v27q0 6.5-2 13.5l53 40q21 17 27 43t-8 49l-48 82q-14 23-39 32t-50-2l-60-26q-11 8-23 15t-24 12l-9 66q-4 26-23.5 44T527-80h-94Zm7-80h79l14-106q31-8 57.5-23.5T639-327l99 41 39-68-86-65q5-14 7-29.5t2-31.5q0-16-2-31.5t-7-29.5l86-65-39-68-99 42q-22-23-48.5-38.5T533-694l-13-106h-79l-14 106q-31 8-57.5 23.5T321-633l-99-41-39 68 86 64q-5 15-7 30t-2 32q0 16 2 31t7 30l-86 65 39 68 99-42q22 23 48.5 38.5T427-266l13 106Zm42-180q58 0 99-41t41-99q0-58-41-99t-99-41q-59 0-99.5 41T342-480q0 58 40.5 99t99.5 41Zm-2-140Z"/></svg>"#,
);

/// Search: Material `search`.
pub const SEARCH: Icon = Icon::svg(
    "openotch-ms-search",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M380-320q-109 0-184.5-75.5T120-580q0-109 75.5-184.5T380-840q109 0 184.5 75.5T640-580q0 44-14 83t-38 69l224 224q11 11 11 28t-11 28q-11 11-28 11t-28-11L532-372q-30 24-69 38t-83 14Zm0-80q75 0 127.5-52.5T560-580q0-75-52.5-127.5T380-760q-75 0-127.5 52.5T200-580q0 75 52.5 127.5T380-400Z"/></svg>"#,
);

/// User account: Material `person`.
pub const USER: Icon = Icon::svg(
    "openotch-ms-person",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M480-480q-66 0-113-47t-47-113q0-66 47-113t113-47q66 0 113 47t47 113q0 66-47 113t-113 47ZM160-240v-32q0-34 17.5-62.5T224-378q62-31 126-46.5T480-440q66 0 130 15.5T736-378q29 15 46.5 43.5T800-272v32q0 33-23.5 56.5T720-160H240q-33 0-56.5-23.5T160-240Zm80 0h480v-32q0-11-5.5-20T700-306q-54-27-109-40.5T480-360q-56 0-111 13.5T260-306q-9 5-14.5 14t-5.5 20v32Zm240-320q33 0 56.5-23.5T560-640q0-33-23.5-56.5T480-720q-33 0-56.5 23.5T400-640q0 33 23.5 56.5T480-560Zm0-80Zm0 400Z"/></svg>"#,
);

/// Left chevron: Material `chevron_left`.
pub const CHEVRON_LEFT: Icon = Icon::svg(
    "openotch-ms-chevron_left",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="m432-480 156 156q11 11 11 28t-11 28q-11 11-28 11t-28-11L348-452q-6-6-8.5-13t-2.5-15q0-8 2.5-15t8.5-13l184-184q11-11 28-11t28 11q11 11 11 28t-11 28L432-480Z"/></svg>"#,
);

/// Right chevron: Material `chevron_right`.
pub const CHEVRON_RIGHT: Icon = Icon::svg(
    "openotch-ms-chevron_right",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M504-480 348-636q-11-11-11-28t11-28q11-11 28-11t28 11l184 184q6 6 8.5 13t2.5 15q0 8-2.5 15t-8.5 13L404-268q-11 11-28 11t-28-11q-11-11-11-28t11-28l156-156Z"/></svg>"#,
);

/// Down chevron: Material `expand_more`.
pub const CHEVRON_DOWN: Icon = Icon::svg(
    "openotch-ms-expand_more",
    r#"<svg viewBox="0 -960 960 960"><path fill="currentColor" d="M480-362q-8 0-15-2.5t-13-8.5L268-557q-11-11-11-28t11-28q11-11 28-11t28 11l156 156 156-156q11-11 28-11t28 11q11 11 11 28t-11 28L508-373q-6 6-13 8.5t-15 2.5Z"/></svg>"#,
);
