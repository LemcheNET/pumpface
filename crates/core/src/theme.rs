use crate::{Colour, Widget};
use serde::{Deserialize, Serialize};

/// The built-in themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeName {
    /// The colours of the Quantum Dark KDE colour scheme.
    #[default]
    QuantumDark,
    /// The colours of the Quantum Light KDE colour scheme.
    QuantumLight,
    /// Thin lines and one grey accent.
    Minimal,
    /// White and yellow on black, with thick lines.
    HighContrast,
    /// The colours of the project itself; see `branding/PALETTE.md`.
    Pumpface,
}

/// The look every widget shares unless it overrides a colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Behind everything.
    pub background: Colour,
    /// Values and the clock.
    pub foreground: Colour,
    /// Labels and units.
    pub muted: Colour,
    /// The unfilled part of a dial or bar.
    pub track: Colour,
    /// The filled part of a dial or bar.
    pub accent: Colour,
    /// The line of a graph.
    pub graph: Colour,
    /// A reading at or above its `warn` threshold.
    pub warning: Colour,
    /// A reading at or above its `critical` threshold.
    pub critical: Colour,
    /// Line width of dials in pixels; graphs use a quarter of it.
    pub stroke: f32,
}

impl ThemeName {
    /// Every theme.
    pub const ALL: [Self; 5] =
        [Self::QuantumDark, Self::QuantumLight, Self::Minimal, Self::HighContrast, Self::Pumpface];

    /// The name in the YAML.
    pub const fn name(self) -> &'static str {
        match self {
            Self::QuantumDark => "quantum-dark",
            Self::QuantumLight => "quantum-light",
            Self::Minimal => "minimal",
            Self::HighContrast => "high-contrast",
            Self::Pumpface => "pumpface",
        }
    }

    /// The theme behind the name.
    pub const fn theme(self) -> Theme {
        let c = Colour::rgb;
        match self {
            Self::QuantumDark => Theme {
                background: c(20, 22, 24),
                foreground: c(252, 252, 252),
                muted: c(161, 169, 177),
                track: c(49, 54, 59),
                accent: c(61, 174, 233),
                graph: c(61, 174, 233),
                warning: c(246, 116, 0),
                critical: c(218, 68, 83),
                stroke: 18.0,
            },
            Self::QuantumLight => Theme {
                background: c(239, 240, 241),
                foreground: c(35, 38, 41),
                muted: c(112, 125, 138),
                track: c(210, 213, 216),
                accent: c(61, 174, 233),
                graph: c(61, 174, 233),
                warning: c(246, 116, 0),
                critical: c(218, 68, 83),
                stroke: 18.0,
            },
            Self::Minimal => Theme {
                background: c(0, 0, 0),
                foreground: c(230, 230, 230),
                muted: c(130, 130, 130),
                track: c(38, 38, 38),
                accent: c(200, 200, 200),
                graph: c(200, 200, 200),
                warning: c(246, 116, 0),
                critical: c(218, 68, 83),
                stroke: 6.0,
            },
            Self::HighContrast => Theme {
                background: c(0, 0, 0),
                foreground: c(255, 255, 255),
                muted: c(255, 255, 255),
                track: c(70, 70, 70),
                accent: c(255, 221, 0),
                graph: c(255, 221, 0),
                warning: c(255, 140, 0),
                critical: c(255, 64, 64),
                stroke: 26.0,
            },
            Self::Pumpface => Theme {
                background: c(18, 25, 38),
                foreground: c(248, 250, 252),
                muted: c(148, 163, 184),
                track: c(51, 65, 85),
                accent: c(0, 255, 136),
                graph: c(0, 245, 212),
                warning: c(246, 116, 0),
                critical: c(218, 68, 83),
                stroke: 18.0,
            },
        }
    }
}

impl Theme {
    /// The colour of a widget that has none of its own.
    pub const fn colour_of(&self, widget: &Widget) -> Colour {
        match widget {
            Widget::Arc(_) | Widget::Ring(_) | Widget::Bar(_) => self.accent,
            Widget::Graph(_) => self.graph,
            Widget::Value(_) | Widget::Clock(_) | Widget::Text(_) => self.foreground,
            Widget::Date(_) => self.muted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Layout;

    #[test]
    fn every_theme_has_the_name_that_the_yaml_uses() {
        for theme in ThemeName::ALL {
            let yaml = format!("version: 1\nname: Test\ntheme: {}\n", theme.name());
            assert_eq!(Layout::from_yaml(&yaml).unwrap().theme, theme);
        }
    }
}
