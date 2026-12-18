//! Visual 75% keyboard layout and the default LED index map.
//!
//! The LED indices come from OpenRGB's Kreo Swarm75 definition (same
//! SinoWealth 010C platform). If a Hive 75 v2 revision wires its matrix
//! differently, the indices can be adjusted here without touching the UI.

pub const KEY_UNIT: f32 = 19.0;
pub const KEY_GAP: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct KeyDef {
    pub label: &'static str,
    /// Width in keyboard units.
    pub units: f32,
    /// LED index in the 520-byte lighting frame.
    pub led: usize,
}

const fn k(label: &'static str, units: f32, led: usize) -> KeyDef {
    KeyDef { label, units, led }
}

pub fn rows() -> Vec<Vec<KeyDef>> {
    vec![
        vec![
            k("Esc", 1.0, 0),
            k("F1", 1.0, 12),
            k("F2", 1.0, 18),
            k("F3", 1.0, 24),
            k("F4", 1.0, 30),
            k("F5", 1.0, 36),
            k("F6", 1.0, 42),
            k("F7", 1.0, 48),
            k("F8", 1.0, 54),
            k("F9", 1.0, 60),
            k("F10", 1.0, 66),
            k("F11", 1.0, 72),
            k("F12", 1.0, 78),
        ],
        vec![
            k("~", 1.0, 1),
            k("1", 1.0, 7),
            k("2", 1.0, 13),
            k("3", 1.0, 19),
            k("4", 1.0, 25),
            k("5", 1.0, 31),
            k("6", 1.0, 37),
            k("7", 1.0, 43),
            k("8", 1.0, 49),
            k("9", 1.0, 55),
            k("0", 1.0, 61),
            k("-", 1.0, 67),
            k("=", 1.0, 73),
            k("Back", 2.0, 79),
            k("Del", 1.0, 91),
        ],
        vec![
            k("Tab", 1.5, 2),
            k("Q", 1.0, 8),
            k("W", 1.0, 14),
            k("E", 1.0, 20),
            k("R", 1.0, 26),
            k("T", 1.0, 32),
            k("Y", 1.0, 38),
            k("U", 1.0, 44),
            k("I", 1.0, 50),
            k("O", 1.0, 56),
            k("P", 1.0, 62),
            k("[", 1.0, 68),
            k("]", 1.0, 74),
            k("\\", 1.5, 80),
            k("PgU", 1.0, 92),
        ],
        vec![
            k("Caps", 1.75, 3),
            k("A", 1.0, 9),
            k("S", 1.0, 15),
            k("D", 1.0, 21),
            k("F", 1.0, 27),
            k("G", 1.0, 33),
            k("H", 1.0, 39),
            k("J", 1.0, 45),
            k("K", 1.0, 51),
            k("L", 1.0, 57),
            k(";", 1.0, 63),
            k("'", 1.0, 69),
            k("Enter", 2.25, 81),
            k("PgD", 1.0, 93),
        ],
        vec![
            k("Shift", 2.25, 4),
            k("Z", 1.0, 10),
            k("X", 1.0, 16),
            k("C", 1.0, 22),
            k("V", 1.0, 28),
            k("B", 1.0, 34),
            k("N", 1.0, 40),
            k("M", 1.0, 46),
            k(",", 1.0, 52),
            k(".", 1.0, 58),
            k("/", 1.0, 64),
            k("Shift", 2.75, 82),
            k("End", 1.0, 94),
            k("↑", 1.0, 88),
        ],
        vec![
            k("Ctrl", 1.25, 5),
            k("Win", 1.25, 11),
            k("Alt", 1.25, 17),
            k("Space", 5.5, 35),
            k("Alt", 1.25, 53),
            k("Fn", 1.25, 59),
            k("Menu", 1.25, 90),
            k("Ctrl", 1.25, 65),
            k("←", 1.0, 83),
            k("↓", 1.0, 89),
            k("→", 1.0, 95),
        ],
    ]
}

pub fn key_at_led(led: usize) -> Option<KeyDef> {
    rows().into_iter().flatten().find(|k| k.led == led)
}
