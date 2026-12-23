#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Theme {
    Signal,
    Glass,
    Precision,
}
impl Theme {
    pub fn next(self) -> Self {
        match self {
            Self::Signal => Self::Glass,
            Self::Glass => Self::Precision,
            Self::Precision => Self::Signal,
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Self::Signal => "SIGNAL",
            Self::Glass => "GLASS",
            Self::Precision => "PRECISION",
        }
    }
    pub fn palette(self) -> Palette {
        match self {
            Self::Signal => Palette {

                panel_bg: rgb(0x11, 0x18, 0x20),
                panel_edge: rgb(0x1c, 0x27, 0x33),
                panel_top: rgb(0x3d, 0xff, 0xf0),
                text: rgb(0xe8, 0xee, 0xf5),
                muted: rgb(0x7a, 0x8a, 0x9a),
                dim: rgb(0x4a, 0x5a, 0x6a),
                accent: rgb(0x3d, 0xff, 0xf0),
                accent_bg: rgb(0x12, 0x2a, 0x2c),
                danger: rgb(0xff, 0x5c, 0x7a),
                danger_bg: rgb(0x2a, 0x14, 0x1c),
                chip_bg: rgb(0x1a, 0x24, 0x30),
                chip_edge: rgb(0x2a, 0x38, 0x48),
                primary_bg: rgb(0x3d, 0xff, 0xf0),
                primary_text: rgb(0x04, 0x10, 0x18),
                overlay_dim: rgb(0x04, 0x08, 0x0c),
                selection_border: rgb(0x3d, 0xff, 0xf0),
                badge_bg: rgb(0x11, 0x18, 0x20),
                badge_edge: rgb(0x1c, 0x27, 0x33),
                badge_value: rgb(0x3d, 0xff, 0xf0),
                radius: 8,
                selection_radius: 0,
                style: Style::Signal,
            },
            Self::Glass => Palette {

                panel_bg: rgb(0x2a, 0x2c, 0x3c),
                panel_edge: rgb(0x50, 0x52, 0x68),
                panel_top: rgb(0x6c, 0x5c, 0xe7),
                text: rgb(0xff, 0xff, 0xff),
                muted: rgb(0xb0, 0xb6, 0xc8),
                dim: rgb(0x7a, 0x80, 0x94),
                accent: rgb(0x6c, 0x5c, 0xe7),
                accent_bg: rgb(0x3a, 0x34, 0x6a),
                danger: rgb(0xff, 0x8a, 0x9a),
                danger_bg: rgb(0x3c, 0x2a, 0x38),
                chip_bg: rgb(0x3a, 0x3c, 0x50),
                chip_edge: rgb(0x56, 0x58, 0x70),
                primary_bg: rgb(0x6c, 0x5c, 0xe7),
                primary_text: rgb(0xff, 0xff, 0xff),
                overlay_dim: rgb(0x12, 0x0a, 0x30),
                selection_border: rgb(0xff, 0xff, 0xff),
                badge_bg: rgb(0x2a, 0x2c, 0x3c),
                badge_edge: rgb(0x6c, 0x5c, 0xe7),
                badge_value: rgb(0xff, 0xff, 0xff),
                radius: 16,
                selection_radius: 14,
                style: Style::Glass,
            },
            Self::Precision => Palette {

                panel_bg: rgb(0x10, 0x1a, 0x2c),
                panel_edge: rgb(0x24, 0x34, 0x4c),
                panel_top: rgb(0xff, 0xb0, 0x20),
                text: rgb(0xe8, 0xee, 0xf6),
                muted: rgb(0x8a, 0xa0, 0xb8),
                dim: rgb(0x5a, 0x70, 0x88),
                accent: rgb(0xff, 0xb0, 0x20),
                accent_bg: rgb(0x2c, 0x24, 0x10),
                danger: rgb(0xf0, 0x71, 0x78),
                danger_bg: rgb(0x2c, 0x14, 0x18),
                chip_bg: rgb(0x15, 0x22, 0x38),
                chip_edge: rgb(0x24, 0x34, 0x4c),
                primary_bg: rgb(0xff, 0xb0, 0x20),
                primary_text: rgb(0x0b, 0x12, 0x20),
                overlay_dim: rgb(0x04, 0x0a, 0x12),
                selection_border: rgb(0xff, 0xb0, 0x20),
                badge_bg: rgb(0x10, 0x1a, 0x2c),
                badge_edge: rgb(0xff, 0xb0, 0x20),
                badge_value: rgb(0xff, 0xb0, 0x20),
                radius: 2,
                selection_radius: 0,
                style: Style::Precision,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Signal,
    Glass,
    Precision,
}

pub struct Palette {
    pub panel_bg: u32,
    pub panel_edge: u32,
    pub panel_top: u32,
    pub text: u32,
    pub muted: u32,
    pub dim: u32,
    pub accent: u32,
    pub accent_bg: u32,
    pub danger: u32,
    pub danger_bg: u32,
    pub chip_bg: u32,
    pub chip_edge: u32,
    pub primary_bg: u32,
    pub primary_text: u32,
    pub overlay_dim: u32,
    pub selection_border: u32,
    pub badge_bg: u32,
    pub badge_edge: u32,
    pub badge_value: u32,
    pub radius: i32,
    pub selection_radius: i32,
    pub style: Style,
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModeLabel {
    Idle,
    Sampling,
    Magnifying,
}

impl ModeLabel {
    pub fn text(self) -> &'static str {
        match self {
            Self::Idle => "En reposo",
            Self::Sampling => "Seleccionando",
            Self::Magnifying => "Ampliando",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Self::Idle => "IDLE",
            Self::Sampling => "SAMPLE",
            Self::Magnifying => "LIVE",
        }
    }
}
