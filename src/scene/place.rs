//! The backgrounds: which ones there are, their water and their light.

use crate::lang::Msg;
use crate::util::hex;
use glam::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Reef,
    Kelp,
    Wreck,
    Temple,
    Deep,
}

pub const ALL_PLACES: [Place; 5] = [Place::Reef, Place::Kelp, Place::Wreck, Place::Temple, Place::Deep];

/// Water colours (day, night) and how the light behaves.
pub struct Water {
    pub top: (u32, u32),
    pub mid: (u32, u32),
    pub deep: (u32, u32),
    pub absorb: Vec3,
    pub sun: f32,
    pub shaft: f32,
    pub caustic: f32,
    /// How much the net of light on the sea floor fades with distance.
    pub caustic_fade: f32,
}

impl Place {
    /// Its name in the settings file and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Place::Reef => "reef",
            Place::Kelp => "kelp",
            Place::Wreck => "wreck",
            Place::Temple => "temple",
            Place::Deep => "deep",
        }
    }

    pub fn from_key(key: &str) -> Option<Place> {
        ALL_PLACES.into_iter().find(|p| p.key() == key)
    }

    pub fn title(self) -> Msg {
        match self {
            Place::Reef => Msg::PlaceReef,
            Place::Kelp => Msg::PlaceKelp,
            Place::Wreck => Msg::PlaceWreck,
            Place::Temple => Msg::PlaceTemple,
            Place::Deep => Msg::PlaceDeep,
        }
    }

    /// Its place in `ALL_PLACES`; the tray menu speaks in these numbers.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<Place> {
        ALL_PLACES.get(index).copied()
    }

    /// Water so bright that the names of the fish need a dark edge to stay readable.
    pub fn bright(self) -> bool {
        matches!(self, Place::Kelp | Place::Temple)
    }

    pub fn water(self) -> Water {
        let w = |top, mid, deep, absorb: [f32; 3], sun, shaft, caustic| Water { top, mid, deep, absorb: Vec3::from_array(absorb), sun, shaft, caustic, caustic_fade: if self == Place::Reef { 0.0 } else { 0.85 } };
        match self {
            Place::Reef => w((0x58c9d8, 0x1b4c86), (0x127fa3, 0x0b2f66), (0x04304f, 0x03112b), [0.105, 0.043, 0.031], 1.0, 1.0, 1.0),
            Place::Kelp => w((0xd2e27c, 0x1f5a62), (0x4c9650, 0x0c3b48), (0x0c3d24, 0x03191f), [0.062, 0.032, 0.062], 1.1, 1.7, 0.9),
            Place::Wreck => w((0x7cc4b4, 0x1a4a66), (0x24707a, 0x0a2c4a), (0x062c38, 0x031425), [0.078, 0.040, 0.038], 0.9, 1.5, 0.75),
            Place::Temple => w((0x8cecea, 0x2060a0), (0x22a4c2, 0x0d3a7a), (0x074d78, 0x041638), [0.060, 0.027, 0.020], 1.1, 1.2, 1.0),
            Place::Deep => w((0x16407e, 0x16407e), (0x08244f, 0x08244f), (0x030b1e, 0x030b1e), [0.060, 0.042, 0.032], 1.25, 0.4, 0.3),
        }
    }

    /// Sand: (light, dark).
    pub fn sand(self) -> ([f32; 3], [f32; 3]) {
        let (a, b) = match self {
            Place::Reef => (0xd9c79a, 0xb89f6f),
            Place::Kelp => (0xa89a70, 0x6f6a4c),
            Place::Wreck => (0xb9aa82, 0x8a7d5c),
            Place::Temple => (0xe6dab6, 0xc9b684),
            Place::Deep => (0x4a4a50, 0x26272e),
        };
        (hex(a), hex(b))
    }

    /// Rock: two tones every stone lies between.
    pub fn rock(self) -> [[f32; 3]; 2] {
        let (a, b) = match self {
            Place::Reef => (0x6b6558, 0x4f5560),
            Place::Kelp => (0x5f6048, 0x454a40),
            Place::Wreck => (0x5a584e, 0x434a4c),
            Place::Temple => (0x9a9078, 0x77756a),
            Place::Deep => (0x35323a, 0x22242e),
        };
        [hex(a), hex(b)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_background_has_its_own_key_and_number() {
        assert_eq!(Place::default(), Place::Reef);
        for (i, place) in ALL_PLACES.into_iter().enumerate() {
            assert_eq!(place.index(), i);
            assert_eq!(Place::from_index(i), Some(place));
            assert_eq!(Place::from_key(place.key()), Some(place));
        }
        assert_eq!(Place::from_index(ALL_PLACES.len()), None);
        assert_eq!(Place::from_key("moon"), None);
    }
}
