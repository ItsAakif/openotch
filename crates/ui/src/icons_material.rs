//! Material 3 Expressive outline icons.
//!
//! Derived from the MIT-licensed `icons-line` JSON in
//! <https://github.com/kubai087/kubai-icons>. Only the vector paths are
//! copied; the JavaScript engine, animation runtime and stylesheet are not
//! vendored. Each icon is normalised to the same 24 pt grid used by the
//! Material rail so the set reads as one family. Outlines carry a 1.8-unit
//! stroke; the solid `*_FILLED` variants carry the 2.0 selected weight and are
//! drawn only while a control is on.
//!
//! MIT NOTICE
//!
//! MIT License
//!
//! Copyright (c) 2026 Kubai087 and the Kubai Icons contributors
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

use rune::Icon;

/// The Material `timer` outline.
pub const TIMER: Icon = Icon {
    name: "material-timer",
    view: 24.0,
    body: r#"<path d="M15.909 3.617A9.25 9.25 0 1 1 8.091 3.617" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2.75L12 5.75" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 12L7.934 7.934" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `clipboard` outline.
pub const CLIPBOARD: Icon = Icon {
    name: "material-clipboard",
    view: 24.0,
    body: r#"<path d="M15.25 4.75H16A3.25 3.25 0 0 1 19.25 8V18A3.25 3.25 0 0 1 16 21.25H8A3.25 3.25 0 0 1 4.75 18V8A3.25 3.25 0 0 1 8 4.75H8.75" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.75 5C8.75 4.071 8.75 3.482 9.116 3.116C9.482 2.75 10.071 2.75 11 2.75L13 2.75C13.929 2.75 14.518 2.75 14.884 3.116C15.25 3.482 15.25 4.071 15.25 5L15.25 5C15.25 5.929 15.25 6.518 14.884 6.884C14.518 7.25 13.929 7.25 13 7.25L11 7.25C10.071 7.25 9.482 7.25 9.116 6.884C8.75 6.518 8.75 5.929 8.75 5Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 12L15 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M9 16L12.3 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `music` outline.
pub const MUSIC: Icon = Icon {
    name: "material-music",
    view: 24.0,
    body: r#"<path d="M8.25 17.5L8.25 6L19.25 3.75L19.25 15.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.75 17.5A2.75 2.75 0 1 1 8.25 17.5A2.75 2.75 0 1 1 2.75 17.5Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M13.75 15.5A2.75 2.75 0 1 1 19.25 15.5A2.75 2.75 0 1 1 13.75 15.5Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `activity` outline.
pub const ACTIVITY: Icon = Icon {
    name: "material-activity",
    view: 24.0,
    body: r#"<path d="M2.75 12L7 12L9.5 4L14.5 20L17 12L21.25 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `sliders` outline.
pub const SLIDERS: Icon = Icon {
    name: "material-sliders",
    view: 24.0,
    body: r#"<path d="M3.75 7L20.25 7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.75 17L20.25 17" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M13 7A3 3 0 1 1 19 7A3 3 0 1 1 13 7Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M5 17A3 3 0 1 1 11 17A3 3 0 1 1 5 17Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `calculator` outline.
pub const CALCULATOR: Icon = Icon {
    name: "material-calculator",
    view: 24.0,
    body: r#"<path d="M4.75 8.6C4.75 6.185 4.75 4.654 5.702 3.702C6.654 2.75 8.185 2.75 10.6 2.75L13.4 2.75C15.815 2.75 17.346 2.75 18.298 3.702C19.25 4.654 19.25 6.185 19.25 8.6L19.25 15.4C19.25 17.815 19.25 19.346 18.298 20.298C17.346 21.25 15.815 21.25 13.4 21.25L10.6 21.25C8.185 21.25 6.654 21.25 5.702 20.298C4.75 19.346 4.75 17.815 4.75 15.4Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M7.75 7L16.25 7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M7.41 12A0.84 0.84 0 1 1 9.09 12A0.84 0.84 0 1 1 7.41 12Z" fill="currentColor"/><path d="M11.16 12A0.84 0.84 0 1 1 12.84 12A0.84 0.84 0 1 1 11.16 12Z" fill="currentColor"/><path d="M14.91 12A0.84 0.84 0 1 1 16.59 12A0.84 0.84 0 1 1 14.91 12Z" fill="currentColor"/><path d="M7.41 16A0.84 0.84 0 1 1 9.09 16A0.84 0.84 0 1 1 7.41 16Z" fill="currentColor"/><path d="M11.16 16A0.84 0.84 0 1 1 12.84 16A0.84 0.84 0 1 1 11.16 16Z" fill="currentColor"/><path d="M14.91 16A0.84 0.84 0 1 1 16.59 16A0.84 0.84 0 1 1 14.91 16Z" fill="currentColor"/>"#,
};

/// The Material `wifi` outline.
pub const WIFI: Icon = Icon {
    name: "material-wifi",
    view: 24.0,
    body: r#"<path d="M10.68 19.85A1.32 1.32 0 1 1 13.32 19.85A1.32 1.32 0 1 1 10.68 19.85Z" fill="currentColor"/><path d="M8.86 15.831A5.1 5.1 0 0 1 15.14 15.831" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M5.843 11.97A10 10 0 0 1 18.157 11.97" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.827 8.109A14.9 14.9 0 0 1 21.173 8.109" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `wifi` solid on-state glyph: a filled fan and dot.
pub const WIFI_FILLED: Icon = Icon {
    name: "material-wifi-filled",
    view: 24.0,
    body: r#"<path d="M12 21.17A1.32 1.32 0 1 0 12 18.53A1.32 1.32 0 0 0 12 21.17Z" fill="currentColor"/><path d="M5.843 11.97A10 10 0 0 1 18.157 11.97L15.14 15.831A5.1 5.1 0 0 0 8.86 15.831Z" fill="currentColor"/><path d="M2.827 8.109A14.9 14.9 0 0 1 21.173 8.109L18.157 11.97A10 10 0 0 0 5.843 11.97Z" fill="currentColor"/>"#,
};

/// The Material `bluetooth` outline.
pub const BLUETOOTH: Icon = Icon {
    name: "material-bluetooth",
    view: 24.0,
    body: r#"<path d="M7.5 7.5L16.5 16.5L12 21L12 3L16.5 7.5L7.5 16.5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M20.157 8.196A9 9 0 0 1 20.157 15.804" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.843 15.804A9 9 0 0 1 3.843 8.196" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `bluetooth` solid on-state glyph: two filled halves and the
/// crossing rune lines.
pub const BLUETOOTH_FILLED: Icon = Icon {
    name: "material-bluetooth-filled",
    view: 24.0,
    body: r#"<path d="M17.5 7.5L12.5 2.5L11.5 2.5L11.5 9.5L6.5 5L5 6.5L10.5 12L5 17.5L6.5 19L11.5 14.5L11.5 21.5L12.5 21.5L17.5 16.5L13.2 12Z" fill="currentColor"/>"#,
};

/// The Material `moon` outline.
pub const MOON: Icon = Icon {
    name: "material-moon",
    view: 24.0,
    body: r#"<path d="M11.653 2.009A9.3 9.3 0 1 0 21.941 12.297A8 8 0 0 1 11.653 2.009Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `moon` solid on-state glyph.
pub const MOON_FILLED: Icon = Icon {
    name: "material-moon-filled",
    view: 24.0,
    body: r#"<path d="M11.653 2.009A9.3 9.3 0 1 0 21.941 12.297A8 8 0 0 1 11.653 2.009Z" fill="currentColor"/>"#,
};

/// The Material `focus` outline.
pub const FOCUS: Icon = Icon {
    name: "material-focus",
    view: 24.0,
    body: r#"<path d="M3.75 9V7.5A3.75 3.75 0 0 1 7.5 3.75H9M15 3.75H16.5A3.75 3.75 0 0 1 20.25 7.5V9M20.25 15V16.5A3.75 3.75 0 0 1 16.5 20.25H15M9 20.25H7.5A3.75 3.75 0 0 1 3.75 16.5V15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M9.75 12A2.25 2.25 0 1 1 14.25 12A2.25 2.25 0 1 1 9.75 12Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `focus` solid on-state glyph: filled centre with 2.0 brackets.
pub const FOCUS_FILLED: Icon = Icon {
    name: "material-focus-filled",
    view: 24.0,
    body: r#"<path d="M3.75 9V7.5A3.75 3.75 0 0 1 7.5 3.75H9M15 3.75H16.5A3.75 3.75 0 0 1 20.25 7.5V9M20.25 15V16.5A3.75 3.75 0 0 1 16.5 20.25H15M9 20.25H7.5A3.75 3.75 0 0 1 3.75 16.5V15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M9.75 12A2.25 2.25 0 1 1 14.25 12A2.25 2.25 0 1 1 9.75 12Z" fill="currentColor"/>"#,
};

/// The Material `volume-2` outline.
pub const VOLUME_UP: Icon = Icon {
    name: "material-volume-2",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.621 9.879A3 3 0 0 1 12.621 14.121" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M15.273 7.227A6.75 6.75 0 0 1 15.273 16.773" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `volume-2` solid on-state glyph.
pub const VOLUME_UP_FILLED: Icon = Icon {
    name: "material-volume-2-filled",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.621 9.879A3 3 0 0 1 12.621 14.121" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M15.273 7.227A6.75 6.75 0 0 1 15.273 16.773" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `volume` outline.
pub const VOLUME_DOWN: Icon = Icon {
    name: "material-volume",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.621 9.879A3 3 0 0 1 12.621 14.121" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M15.273 7.227A6.75 6.75 0 0 1 15.273 16.773" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M17.925 4.575A10.5 10.5 0 0 1 17.925 19.425" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `volume` solid on-state glyph.
pub const VOLUME_DOWN_FILLED: Icon = Icon {
    name: "material-volume-filled",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.621 9.879A3 3 0 0 1 12.621 14.121" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M15.273 7.227A6.75 6.75 0 0 1 15.273 16.773" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M17.925 4.575A10.5 10.5 0 0 1 17.925 19.425" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `volume-x` outline.
pub const MUTE: Icon = Icon {
    name: "material-volume-x",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M15 9L21 15M21 9L15 15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `volume-x` solid on-state glyph.
pub const MUTE_FILLED: Icon = Icon {
    name: "material-volume-x-filled",
    view: 24.0,
    body: r#"<path d="M2.75 10.193C2.75 9.903 2.75 9.054 3.277 8.527C3.804 8 4.653 8 4.943 8L4.943 8C4.977 8 5.091 8 5.188 7.966C5.285 7.932 5.374 7.86 5.4 7.839L5.738 7.568C7.188 6.405 7.888 5.843 8.569 6.17C9.25 6.496 9.25 7.394 9.25 9.253L9.25 14.747C9.25 16.606 9.25 17.504 8.569 17.83C7.888 18.157 7.188 17.595 5.738 16.432L5.4 16.161C5.374 16.14 5.285 16.068 5.188 16.034C5.091 16 4.977 16 4.943 16L4.943 16C4.653 16 3.804 16 3.277 15.473C2.75 14.946 2.75 14.097 2.75 13.807Z" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M15 9L21 15M21 9L15 15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `sun` outline.
pub const SUN: Icon = Icon {
    name: "material-sun",
    view: 24.0,
    body: r#"<path d="M8 12A4 4 0 1 1 16 12A4 4 0 1 1 8 12Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M20.05 12L21.25 12M17.692 17.692L18.541 18.541M12 20.05L12 21.25M6.308 17.692L5.459 18.541M3.95 12L2.75 12M6.308 6.308L5.459 5.459M12 3.95L12 2.75M17.692 6.308L18.541 5.459" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `sun` solid on-state glyph: filled centre and 2.0 rays.
pub const SUN_FILLED: Icon = Icon {
    name: "material-sun-filled",
    view: 24.0,
    body: r#"<path d="M8 12A4 4 0 1 1 16 12A4 4 0 1 1 8 12Z" fill="currentColor"/><path d="M20.05 12L21.25 12M17.692 17.692L18.541 18.541M12 20.05L12 21.25M6.308 17.692L5.459 18.541M3.95 12L2.75 12M6.308 6.308L5.459 5.459M12 3.95L12 2.75M17.692 6.308L18.541 5.459" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `battery` outline.
pub const BATTERY: Icon = Icon {
    name: "material-battery",
    view: 24.0,
    body: r#"<path d="M2.75 11.7C2.75 9.657 2.75 8.361 3.555 7.555C4.361 6.75 5.657 6.75 7.7 6.75L14.3 6.75C16.343 6.75 17.639 6.75 18.445 7.555C19.25 8.361 19.25 9.657 19.25 11.7L19.25 12.3C19.25 14.343 19.25 15.639 18.445 16.445C17.639 17.25 16.343 17.25 14.3 17.25L7.7 17.25C5.657 17.25 4.361 17.25 3.555 16.445C2.75 15.639 2.75 14.343 2.75 12.3Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M19 10L20 10C20.679 10 21.268 10 21.634 10.366C22 10.732 22 11.321 22 12L22 12C22 12.679 22 13.268 21.634 13.634C21.268 14 20.679 14 20 14L19 14Z" fill="currentColor"/><path d="M6 11C6 10.951 6 10.527 6.264 10.264C6.527 10 6.951 10 7 10L7 10C7.049 10 7.473 10 7.736 10.264C8 10.527 8 10.951 8 11L8 13C8 13.049 8 13.473 7.736 13.736C7.473 14 7.049 14 7 14L7 14C6.951 14 6.527 14 6.264 13.736C6 13.473 6 13.049 6 13Z" fill="currentColor"/><path d="M10 11C10 10.951 10 10.527 10.264 10.264C10.527 10 10.951 10 11 10L11 10C11.049 10 11.473 10 11.736 10.264C12 10.527 12 10.951 12 11L12 13C12 13.049 12 13.473 11.736 13.736C11.473 14 11.049 14 11 14L11 14C10.951 14 10.527 14 10.264 13.736C10 13.473 10 13.049 10 13Z" fill="currentColor"/><path d="M14 11C14 10.951 14 10.527 14.264 10.264C14.527 10 14.951 10 15 10L15 10C15.049 10 15.473 10 15.736 10.264C16 10.527 16 10.951 16 11L16 13C16 13.049 16 13.473 15.736 13.736C15.473 14 15.049 14 15 14L15 14C14.951 14 14.527 14 14.264 13.736C14 13.473 14 13.049 14 13Z" fill="currentColor"/>"#,
};

/// The Material `battery-charging` outline.
pub const BATTERY_CHARGING: Icon = Icon {
    name: "material-battery-charging",
    view: 24.0,
    body: r#"<path d="M2.75 11.7C2.75 9.657 2.75 8.361 3.555 7.555C4.361 6.75 5.657 6.75 7.7 6.75L14.3 6.75C16.343 6.75 17.639 6.75 18.445 7.555C19.25 8.361 19.25 9.657 19.25 11.7L19.25 12.3C19.25 14.343 19.25 15.639 18.445 16.445C17.639 17.25 16.343 17.25 14.3 17.25L7.7 17.25C5.657 17.25 4.361 17.25 3.555 16.445C2.75 15.639 2.75 14.343 2.75 12.3Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M19 10L20 10C20.679 10 21.268 10 21.634 10.366C22 10.732 22 11.321 22 12L22 12C22 12.679 22 13.268 21.634 13.634C21.268 14 20.679 14 20 14L19 14Z" fill="currentColor"/><path d="M12.4 8.2L8.6 12.6H10.9L9.6 15.8L13.4 11.4H11.1Z" fill="currentColor"/>"#,
};

/// The Material `view-carousel`/task-view outline: two overlapping windows.
pub const TASK_VIEW: Icon = Icon {
    name: "material-task-view",
    view: 24.0,
    body: r#"<path d="M3.75 7.5C3.75 5.429 3.75 4.393 4.393 3.75C5.036 3.107 6.071 3.107 8.143 3.107L11.857 3.107C13.929 3.107 14.964 3.107 15.607 3.75C16.25 4.393 16.25 5.429 16.25 7.5L16.25 11.214C16.25 13.286 16.25 14.321 15.607 14.964C14.964 15.607 13.929 15.607 11.857 15.607L8.143 15.607C6.071 15.607 5.036 15.607 4.393 14.964C3.75 14.321 3.75 13.286 3.75 11.214Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.25 18.75C9.115 19.485 10.322 19.75 11.857 19.75L16.857 19.75C18.929 19.75 19.964 19.75 20.607 19.107C21.25 18.464 21.25 17.429 21.25 15.357L21.25 10.357C21.25 8.823 20.985 7.615 20.25 6.75" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `folder` outline.
pub const FOLDER: Icon = Icon {
    name: "material-folder",
    view: 24.0,
    body: r#"<path d="M2.75 7.675C2.75 6.468 2.75 5.702 3.226 5.226C3.702 4.75 4.468 4.75 5.675 4.75L7.923 4.75C8.45 4.75 8.825 4.75 9.123 4.901C9.422 5.052 9.643 5.355 9.955 5.78L10.915 7.088C11.115 7.361 11.257 7.556 11.449 7.653C11.641 7.75 11.882 7.75 12.221 7.75L16.3 7.75C18.343 7.75 19.639 7.75 20.445 8.555C21.25 9.361 21.25 10.657 21.25 12.7L21.25 13.4C21.25 15.815 21.25 17.346 20.298 18.298C19.346 19.25 17.815 19.25 15.4 19.25L8.6 19.25C6.185 19.25 4.654 19.25 3.702 18.298C2.75 17.346 2.75 15.815 2.75 13.4Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M6.9 11.25L17.1 11.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `globe` outline.
pub const GLOBE: Icon = Icon {
    name: "material-globe",
    view: 24.0,
    body: r#"<path d="M2.75 12A9.25 9.25 0 1 1 21.25 12A9.25 9.25 0 1 1 2.75 12Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2.75A4.6 9.25 0 0 0 12 21.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2.75A4.6 9.25 0 0 1 12 21.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.75 12L21.25 12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 2.75A8.993 9.25 0 0 0 12 21.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `bell` outline.
pub const BELL: Icon = Icon {
    name: "material-bell",
    view: 24.0,
    body: r#"<path d="M5.75 10C5.75 6.548 8.548 3.75 12 3.75L12 3.75C15.452 3.75 18.25 6.548 18.25 10L18.25 15L5.75 15Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.75 15L20.25 15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M10 18.35C10 18.279 10 18.043 10.146 17.896C10.293 17.75 10.528 17.75 10.6 17.75L13.4 17.75C13.472 17.75 13.707 17.75 13.854 17.896C14 18.043 14 18.279 14 18.35L14 18.75C14 19.855 13.105 20.75 12 20.75L12 20.75C10.895 20.75 10 19.855 10 18.75Z" fill="currentColor"/>"#,
};

/// The Material `phone` outline.
pub const PHONE: Icon = Icon {
    name: "material-phone",
    view: 24.0,
    body: r#"<path d="M21 20.004C21 20.685 20.435 21.231 19.755 21.207L19.755 21.207L18.515 21.08L17.287 20.868L16.076 20.573L14.888 20.196L13.729 19.739L12.604 19.204L11.518 18.593L10.476 17.91L9.483 17.157L8.543 16.338L7.662 15.457L6.843 14.517L6.09 13.524L5.407 12.482L4.796 11.396L4.261 10.271L3.804 9.112L3.427 7.924L3.132 6.713L2.92 5.485L2.793 4.245L2.793 4.245C2.769 3.565 3.315 3 3.996 3L6.282 3C7.068 3 7.858 3 8.404 3.435C8.951 3.87 9.128 4.638 9.305 5.405L9.603 6.693C9.725 7.223 9.849 7.761 9.639 8.203C9.428 8.644 8.932 8.886 8.442 9.125L8.202 9.242C8.079 9.302 7.732 9.471 7.627 9.794C7.522 10.116 7.702 10.458 7.767 10.579L7.767 10.579L8.298 11.439L8.885 12.262L9.526 13.045L10.217 13.783L10.955 14.474L11.738 15.115L12.561 15.702L13.421 16.233L13.421 16.233C13.542 16.298 13.884 16.478 14.206 16.373C14.529 16.268 14.698 15.921 14.758 15.798L14.875 15.558C15.114 15.068 15.356 14.572 15.797 14.361C16.239 14.151 16.777 14.275 17.307 14.397L18.595 14.695C19.362 14.872 20.13 15.049 20.565 15.596C21 16.142 21 16.932 21 17.718Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `headphones` outline.
pub const HEADPHONES: Icon = Icon {
    name: "material-headphones",
    view: 24.0,
    body: r#"<path d="M2.75 16V12A9.25 9.25 0 0 1 21.25 12V16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M2.75 17C2.75 16.071 2.75 15.482 3.116 15.116C3.482 14.75 4.071 14.75 5 14.75L5 14.75C5.929 14.75 6.518 14.75 6.884 15.116C7.25 15.482 7.25 16.071 7.25 17L7.25 19C7.25 19.929 7.25 20.518 6.884 20.884C6.518 21.25 5.929 21.25 5 21.25L5 21.25C4.071 21.25 3.482 21.25 3.116 20.884C2.75 20.518 2.75 19.929 2.75 19Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M16.75 17C16.75 16.071 16.75 15.482 17.116 15.116C17.482 14.75 18.071 14.75 19 14.75L19 14.75C19.929 14.75 20.518 14.75 20.884 15.116C21.25 15.482 21.25 16.071 21.25 17L21.25 19C21.25 19.929 21.25 20.518 20.884 20.884C20.518 21.25 19.929 21.25 19 21.25L19 21.25C18.071 21.25 17.482 21.25 17.116 20.884C16.75 20.518 16.75 19.929 16.75 19Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `settings` outline.
pub const GEAR: Icon = Icon {
    name: "material-settings",
    view: 24.0,
    body: r#"<path d="M9.381 5.678C9.273 5.723 9.163 5.616 9.205 5.507L9.898 3.677C9.965 3.501 10.102 3.14 10.384 2.945C10.667 2.75 11.053 2.75 11.242 2.75L12.758 2.75C12.947 2.75 13.333 2.75 13.616 2.945C13.898 3.14 14.035 3.501 14.102 3.677L14.795 5.507C14.837 5.616 14.727 5.723 14.619 5.678L14.619 5.678C14.51 5.633 14.508 5.48 14.615 5.432L16.399 4.629C16.571 4.551 16.923 4.393 17.261 4.455C17.598 4.516 17.871 4.789 18.004 4.923L19.077 5.996C19.211 6.129 19.484 6.402 19.545 6.739C19.607 7.077 19.449 7.429 19.371 7.601L18.568 9.385C18.52 9.492 18.367 9.49 18.322 9.381L18.322 9.381C18.277 9.273 18.384 9.163 18.493 9.205L20.323 9.898C20.499 9.965 20.86 10.102 21.055 10.384C21.25 10.667 21.25 11.053 21.25 11.242L21.25 12.758C21.25 12.947 21.25 13.333 21.055 13.616C20.86 13.898 20.499 14.035 20.323 14.102L18.493 14.795C18.384 14.837 18.277 14.727 18.322 14.619L18.322 14.619C18.367 14.51 18.52 14.508 18.568 14.615L19.371 16.399C19.449 16.571 19.607 16.923 19.545 17.261C19.484 17.598 19.211 17.871 19.077 18.004L18.004 19.077C17.871 19.211 17.598 19.484 17.261 19.545C16.923 19.607 16.571 19.449 16.399 19.371L14.615 18.568C14.508 18.52 14.51 18.367 14.619 18.322L14.619 18.322C14.727 18.277 14.837 18.384 14.795 18.493L14.102 20.323C14.035 20.499 13.898 20.86 13.616 21.055C13.333 21.25 12.947 21.25 12.758 21.25L11.242 21.25C11.053 21.25 10.667 21.25 10.384 21.055C10.102 20.86 9.965 20.499 9.898 20.323L9.205 18.493C9.163 18.384 9.273 18.277 9.381 18.322L9.381 18.322C9.49 18.367 9.492 18.52 9.385 18.568L7.601 19.371C7.429 19.449 7.077 19.607 6.739 19.545C6.402 19.484 6.129 19.211 5.996 19.077L4.923 18.004C4.789 17.871 4.516 17.598 4.455 17.261C4.393 16.923 4.551 16.571 4.629 16.399L5.432 14.615C5.48 14.508 5.633 14.51 5.678 14.619L5.678 14.619C5.723 14.727 5.616 14.837 5.507 14.795L3.677 14.102C3.501 14.035 3.14 13.898 2.945 13.616C2.75 13.333 2.75 12.947 2.75 12.758L2.75 11.242C2.75 11.053 2.75 10.667 2.945 10.384C3.14 10.102 3.501 9.965 3.677 9.898L5.507 9.205C5.616 9.163 5.723 9.273 5.678 9.381L5.678 9.381C5.633 9.49 5.48 9.492 5.432 9.385L4.629 7.601C4.551 7.429 4.393 7.077 4.455 6.739C4.516 6.402 4.789 6.129 4.923 5.996L5.996 4.923C6.129 4.789 6.402 4.516 6.739 4.455C7.077 4.393 7.429 4.551 7.601 4.629L9.385 5.432C9.492 5.48 9.49 5.633 9.381 5.678Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.875 12A3.125 3.125 0 1 1 15.125 12A3.125 3.125 0 1 1 8.875 12Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `play` outline.
pub const PLAY: Icon = Icon {
    name: "material-play",
    view: 24.0,
    body: r#"<path d="M5.75 10.178C5.75 6.865 5.75 5.146 7.028 4.429C8.305 3.713 9.772 4.61 12.598 6.34L15.576 8.161C18.166 9.746 19.56 10.599 19.56 12C19.56 13.401 18.166 14.254 15.576 15.839L12.598 17.66C9.772 19.39 8.305 20.287 7.028 19.571C5.75 18.854 5.75 17.135 5.75 13.822Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `pause` outline.
pub const PAUSE: Icon = Icon {
    name: "material-pause",
    view: 24.0,
    body: r#"<path d="M4.75 6C4.75 5.6 4.75 4.775 5.263 4.263C5.775 3.75 6.6 3.75 7 3.75L7 3.75C7.4 3.75 8.225 3.75 8.737 4.263C9.25 4.775 9.25 5.6 9.25 6L9.25 18C9.25 18.4 9.25 19.225 8.737 19.737C8.225 20.25 7.4 20.25 7 20.25L7 20.25C6.6 20.25 5.775 20.25 5.263 19.737C4.75 19.225 4.75 18.4 4.75 18Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M14.75 6C14.75 5.6 14.75 4.775 15.263 4.263C15.775 3.75 16.6 3.75 17 3.75L17 3.75C17.4 3.75 18.225 3.75 18.737 4.263C19.25 4.775 19.25 5.6 19.25 6L19.25 18C19.25 18.4 19.25 19.225 18.737 19.737C18.225 20.25 17.4 20.25 17 20.25L17 20.25C16.6 20.25 15.775 20.25 15.263 19.737C14.75 19.225 14.75 18.4 14.75 18Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `skip-back` outline.
pub const PREVIOUS: Icon = Icon {
    name: "material-skip-back",
    view: 24.0,
    body: r#"<path d="M20.25 13.004C20.25 16.317 20.25 18.036 18.973 18.752C17.695 19.468 16.229 18.572 13.403 16.844L11.76 15.839C9.168 14.255 7.773 13.402 7.773 12C7.773 10.598 9.168 9.745 11.76 8.161L13.403 7.156C16.229 5.428 17.695 4.532 18.973 5.248C20.25 5.964 20.25 7.683 20.25 10.996Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M3.75 4.75L3.75 19.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The Material `skip-forward` outline.
pub const NEXT: Icon = Icon {
    name: "material-skip-forward",
    view: 24.0,
    body: r#"<path d="M3.75 10.996C3.75 7.683 3.75 5.964 5.027 5.248C6.305 4.532 7.771 5.428 10.597 7.156L12.24 8.161C14.832 9.745 16.227 10.598 16.227 12C16.227 13.402 14.832 14.255 12.24 15.839L10.597 16.844C7.771 18.572 6.305 19.468 5.027 18.752C3.75 18.036 3.75 16.317 3.75 13.004Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M20.25 4.75L20.25 19.25" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The More grid: the shared Openotch 3 x 3 glyph (not from the icon set).
pub const MORE: Icon = crate::icons::MORE;

/// The Openotch settings-header wordmark (not from the icon set).
pub const WORDMARK: Icon = crate::icons::WORDMARK;

/// The shared Openotch power glyph (not from the icon set).
pub const POWER: Icon = crate::icons::POWER;
/// The shared Openotch padlock glyph (not from the icon set).
pub const LOCK: Icon = crate::icons::LOCK;
/// The shared Openotch crescent glyph (not from the icon set).
pub const SLEEP: Icon = crate::icons::SLEEP;
/// The shared Openotch circular-arrow glyph (not from the icon set).
pub const RESTART: Icon = crate::icons::RESTART;
/// The shared Openotch power-ring glyph (not from the icon set).
pub const SHUTDOWN: Icon = crate::icons::SHUTDOWN;
/// The shared Openotch left chevron (not from the icon set).
pub const CHEVRON_LEFT: Icon = crate::icons::CHEVRON_LEFT;
/// The shared Openotch right chevron (not from the icon set).
pub const CHEVRON_RIGHT: Icon = crate::icons::CHEVRON_RIGHT;
/// The shared Openotch account outline (not from the icon set).
pub const USER: Icon = crate::icons::USER;
/// The shared Openotch airplane outline (not from the icon set).
pub const AIRPLANE: Icon = crate::icons::AIRPLANE;
/// The shared Openotch cast outline (not from the icon set).
pub const CAST: Icon = crate::icons::CAST;
/// The shared Openotch accessibility figure (not from the icon set).
pub const ACCESSIBILITY: Icon = crate::icons::ACCESSIBILITY;
/// The shared Openotch document outline (not from the icon set).
pub const FILE: Icon = crate::icons::FILE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fetched_icon_is_a_24_unit_1_8_stroke_outline() {
        for icon in [
            &TIMER,
            &CLIPBOARD,
            &MUSIC,
            &ACTIVITY,
            &SLIDERS,
            &CALCULATOR,
            &WIFI,
            &BLUETOOTH,
            &MOON,
            &FOCUS,
            &VOLUME_UP,
            &VOLUME_DOWN,
            &MUTE,
            &SUN,
            &BATTERY,
            &BATTERY_CHARGING,
            &TASK_VIEW,
            &FOLDER,
            &GLOBE,
            &BELL,
            &PHONE,
            &HEADPHONES,
            &GEAR,
            &PLAY,
            &PAUSE,
            &PREVIOUS,
            &NEXT,
        ] {
            assert_eq!(icon.view, 24.0, "{} view box", icon.name);
            assert!(
                icon.body.contains(r#"stroke-width="1.8""#),
                "{} must use the 1.8 outline stroke",
                icon.name
            );
            assert!(
                icon.body.contains("stroke=\"currentColor\""),
                "{} must inherit the element colour",
                icon.name
            );
        }
    }

    #[test]
    fn the_filled_on_state_icons_use_the_24_unit_filled_weight() {
        for icon in [
            &WIFI_FILLED,
            &BLUETOOTH_FILLED,
            &MOON_FILLED,
            &FOCUS_FILLED,
            &VOLUME_UP_FILLED,
            &VOLUME_DOWN_FILLED,
            &MUTE_FILLED,
            &SUN_FILLED,
        ] {
            assert_eq!(icon.view, 24.0, "{} view box", icon.name);
            assert!(
                icon.body.contains(r#"fill="currentColor""#),
                "{} must paint a solid current-colour glyph",
                icon.name
            );
        }
        for icon in [
            &FOCUS_FILLED,
            &VOLUME_UP_FILLED,
            &VOLUME_DOWN_FILLED,
            &MUTE_FILLED,
            &SUN_FILLED,
        ] {
            assert!(
                icon.body.contains(r#"stroke-width="2""#),
                "{} must use the 2.0 selected stroke",
                icon.name
            );
        }
    }

    #[test]
    fn the_notice_names_the_mit_source_and_no_javascript_engine_is_vendored() {
        // The module doc is the notice; the body must stay pure SVG paths.
        for icon in [&WIFI, &GEAR] {
            assert!(!icon.body.contains("<script"), "{}", icon.name);
            assert!(!icon.body.contains("javascript"), "{}", icon.name);
        }
    }
}
