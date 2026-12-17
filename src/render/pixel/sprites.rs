/// Physical size of one art pixel (defined in `world`: the scene places by it too).
pub use crate::world::ART_MM;
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    /// Leftmost columns that flick in the second swim frame (tail).
    pub tail_cols: usize,
    pub rows: &'static [&'static str],
    pub palette: &'static [(char, u32)],
}

impl Sprite {
    /// Colour of art pixel (x, y) for swim `frame` (0 or 1); facing right; None = transparent.
    pub fn pixel(&self, x: usize, y: usize, frame: usize) -> Option<u32> {
        let sy = if frame == 1 && x < self.tail_cols {
            if y == 0 {
                return None;
            }
            y - 1
        } else {
            y
        };
        let ch = self.rows[sy].as_bytes()[x] as char;
        self.palette.iter().find(|(c, _)| *c == ch).map(|(_, col)| *col)
    }
}

const TETRA: [&str; 7] = [
    "....bbbbb...",
    "t.bbbbbbbbb.",
    "ttrrrrrrrrbe",
    "ttrrrrrrrrbb",
    "t.wwwwwwwww.",
    "....wwwww...",
    "............",
];

const CLOWN: [&str; 10] = [
    "......oooo......",
    "....oowwoooo....",
    "o..oooowwoooooo.",
    "oo.ooooowwooooe.",
    "oooooooowwoooooo",
    "oooooooowwoooooo",
    "oo.oooooowwoooo.",
    "o...oooowwooo...",
    ".....ooooooo....",
    "................",
];

const ANGEL: [&str; 13] = [
    "..........yy..........",
    ".........yyyy.........",
    "........yysyyy........",
    "y.....yyyysyyyyy......",
    "yy...yyyyysyyyyyyy....",
    "yyy.yyyyyysyyyyyyyye..",
    "yyyyyyyyyysyyyyyyyyyy.",
    "yyy.yyyyyysyyyyyyyyy..",
    "yy...yyyyysyyyyyyy....",
    "y.....yyyysyyyyy......",
    "........yysyyy........",
    ".........yyyy.........",
    "..........yy..........",
];

/// Indexed by species (see `sim::SPECIES`: len = w × ART_MM).
pub static SPRITES: [Sprite; 3] = [
    Sprite {
        w: 12,
        h: 7,
        tail_cols: 2,
        rows: &TETRA,
        palette: &[('b', 0x2a7fd4), ('r', 0xe0403a), ('w', 0xf2f2f2), ('e', 0x101010), ('t', 0x8fc4f0)],
    },
    Sprite { w: 16, h: 10, tail_cols: 3, rows: &CLOWN, palette: &[('o', 0xf07a1a), ('w', 0xf7f7f7), ('e', 0x101010)] },
    Sprite { w: 22, h: 13, tail_cols: 3, rows: &ANGEL, palette: &[('y', 0xf2c230), ('s', 0x3050a0), ('e', 0x101010)] },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SPECIES;

    #[test]
    fn sprites_are_rectangular_and_fully_paletted() {
        for (i, s) in SPRITES.iter().enumerate() {
            assert_eq!(s.rows.len(), s.h, "sprite {i} height");
            for r in s.rows {
                assert_eq!(r.len(), s.w, "sprite {i} row {r:?}");
                for c in r.chars().filter(|&c| c != '.') {
                    assert!(s.palette.iter().any(|(p, _)| *p == c), "sprite {i} char {c}");
                }
            }
            assert_eq!(SPECIES[i].len, s.w as f64 * ART_MM, "species {i} length matches sprite");
        }
    }

    #[test]
    fn tail_frame_shifts_tail_down() {
        let s = &SPRITES[0];
        assert_eq!(s.pixel(0, 0, 1), None);
        assert_eq!(s.pixel(0, 2, 1), s.pixel(0, 1, 0));
        assert_eq!(s.pixel(5, 2, 1), s.pixel(5, 2, 0));
        for row in TETRA {
            assert!(row[..SPRITES[0].tail_cols].chars().all(|c| c == 't' || c == '.'), "tetra tail row {row:?}");
        }
        for (i, s) in SPRITES.iter().enumerate() {
            for row in s.rows {
                assert!(!row[..s.tail_cols].contains('e'), "sprite {i} eye in tail");
            }
            assert!(s.rows.iter().any(|r| r.as_bytes()[s.tail_cols] != b'.'), "sprite {i} column at tail_cols empty");
        }
    }
}
