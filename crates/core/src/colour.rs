use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// A colour with alpha, written in YAML as `"#rrggbb"` or `"#rrggbbaa"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Opacity: 0 is transparent, 255 is opaque.
    pub a: u8,
}

impl Colour {
    /// An opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Parses `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        let [r, g, b, a] =
            if hex.len() == 6 { (value << 8 | 0xff).to_be_bytes() } else { value.to_be_bytes() };
        Some(Self { r, g, b, a })
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| de::Error::custom("a colour is \"#rrggbb\" or \"#rrggbbaa\""))
    }
}

impl Serialize for Colour {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self { r, g, b, a } = self;
        if *a == 255 {
            serializer.collect_str(&format_args!("#{r:02x}{g:02x}{b:02x}"))
        } else {
            serializer.collect_str(&format_args!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_lengths_and_nothing_else() {
        assert_eq!(Colour::parse("#3daee9"), Some(Colour::rgb(61, 174, 233)));
        assert_eq!(Colour::parse("#00000080").map(|c| c.a), Some(128));
        for bad in ["", "#", "3daee9", "#3dae", "#+1+1+1", "#ééé", "#3daee9f"] {
            assert_eq!(Colour::parse(bad), None, "{bad}");
        }
    }
}
