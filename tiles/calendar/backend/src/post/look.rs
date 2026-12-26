//! The look of the picture: the list area, the font and the colours.

#[cfg(test)]
mod tests;

/// The list area, in percent of the background.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Font {
    #[default]
    Inter,
    Montserrat,
    Oswald,
    RobotoCondensed,
    BebasNeue,
    TitilliumWeb,
}

/// The weight of a text.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Weight {
    Regular,
    #[default]
    SemiBold,
    Bold,
}

impl Weight {
    /// As it is written in a look.
    pub fn name(self) -> &'static str {
        match self {
            Weight::Regular => "regular",
            Weight::SemiBold => "semibold",
            Weight::Bold => "bold",
        }
    }

    /// As font files and SVG number it.
    pub fn number(self) -> u16 {
        match self {
            Weight::Regular => 400,
            Weight::SemiBold => 600,
            Weight::Bold => 700,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Look {
    pub area: Area,
    pub font: Font,
    pub colour1: String,
    pub colour2: String,
    pub text_colour: String,
    pub team_prefixes: Vec<String>,
    /// The colour of the panel behind the list.
    pub panel_colour: String,
    /// In percent; 0 is no panel.
    pub panel_opacity: f32,
    pub opponent_weight: Weight,
    /// The height of a row, in percent of the usual one.
    pub row_spacing: u16,
    /// The size of the day headings, in percent of the usual one.
    pub heading_size: u16,
    /// The weight of the day headings' text other than the weekday.
    pub date_weight: Weight,
    /// The number of rows picks the row spacing, the heading size and which
    /// of the two areas the list is in.
    pub auto_adjust: bool,
    /// The area of a weekend of many games, when it has one of its own.
    pub area_many: Option<Area>,
    /// The sizes auto-adjust leaves as they are.
    pub given: Given,
}

/// Which sizes were asked for by name, and not left to the saved look.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Given {
    pub row_spacing: bool,
    pub heading_size: bool,
}

/// The settings as they are written; what is left out has its default.
#[derive(Debug, Default, Clone, Copy)]
pub struct LookInput<'a> {
    pub area: Option<&'a str>,
    pub font: Option<&'a str>,
    pub colour1: Option<&'a str>,
    pub colour2: Option<&'a str>,
    pub text_colour: Option<&'a str>,
    pub team_prefixes: Option<&'a str>,
    pub panel_colour: Option<&'a str>,
    pub panel_opacity: Option<&'a str>,
    pub opponent_weight: Option<&'a str>,
    pub row_spacing: Option<&'a str>,
    pub heading_size: Option<&'a str>,
    pub date_weight: Option<&'a str>,
    pub auto_adjust: bool,
    pub area_many: Option<&'a str>,
}

/// The two colours a chip's text can have.
const CHIP_TEXT: [&str; 2] = ["#ffffff", "#1d130d"];

impl Default for Look {
    fn default() -> Look {
        Look {
            // The right half of the picture
            area: Area {
                left: 50.0,
                top: 0.0,
                width: 50.0,
                height: 100.0,
            },
            font: Font::default(),
            colour1: "#d9dee5".to_string(),
            colour2: "#4a5564".to_string(),
            text_colour: "#ffffff".to_string(),
            team_prefixes: Vec::new(),
            panel_colour: "#000000".to_string(),
            panel_opacity: 0.0,
            opponent_weight: Weight::default(),
            row_spacing: 100,
            heading_size: 100,
            date_weight: Weight::Bold,
            auto_adjust: false,
            area_many: None,
            given: Given::default(),
        }
    }
}

impl Font {
    pub const ALL: [Font; 6] = [
        Font::Inter,
        Font::Montserrat,
        Font::Oswald,
        Font::RobotoCondensed,
        Font::BebasNeue,
        Font::TitilliumWeb,
    ];

    /// The weight this font is drawn in when `weight` is asked for: Bebas
    /// Neue has no SemiBold, and bold stands in.
    pub fn weight(self, weight: Weight) -> Weight {
        match (self, weight) {
            (Font::BebasNeue, Weight::SemiBold) => Weight::Bold,
            _ => weight,
        }
    }

    /// The family name in the font files.
    pub fn family(self) -> &'static str {
        match self {
            Font::Inter => "Inter",
            Font::Montserrat => "Montserrat",
            Font::Oswald => "Oswald",
            Font::RobotoCondensed => "Roboto Condensed",
            Font::BebasNeue => "Bebas Neue",
            Font::TitilliumWeb => "Titillium Web",
        }
    }
}

/// Why a look is refused.
#[derive(Debug, PartialEq)]
pub struct LookError {
    /// The code the routes answer.
    pub reason: &'static str,
    /// What the command says.
    pub message: String,
}

impl LookError {
    fn new(reason: &'static str, message: impl Into<String>) -> LookError {
        LookError {
            reason,
            message: message.into(),
        }
    }
}

impl From<LookError> for String {
    fn from(error: LookError) -> String {
        error.message
    }
}

pub fn validate(input: LookInput) -> Result<Look, LookError> {
    let defaults = Look::default();
    let area = match input.area {
        Some(written) => area(written).ok_or_else(|| {
            LookError::new(
                "area_out_of_bounds",
                "the area is left,top,width,height in percent, inside the picture: \
                 like 50,15,45,75",
            )
        })?,
        None => defaults.area,
    };
    let area_many = input
        .area_many
        .map(|written| {
            self::area(written).ok_or_else(|| {
                LookError::new(
                    "area_many_out_of_bounds",
                    "the area for many games is left,top,width,height in percent, inside the \
                     picture: like 44,10,52,80",
                )
            })
        })
        .transpose()?;
    let font = match input.font {
        Some(name) => Font::ALL
            .into_iter()
            .find(|font| font.family().eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| {
                LookError::new(
                    "font_unknown",
                    "no such font: Inter, Montserrat, Oswald, Roboto Condensed, Bebas Neue \
                     or Titillium Web",
                )
            })?,
        None => defaults.font,
    };
    let opponent_weight = weight(
        "opponent_weight_unknown",
        "the opponent weight",
        input.opponent_weight,
        defaults.opponent_weight,
    )?;
    let team_prefixes = input
        .team_prefixes
        .unwrap_or_default()
        .split(',')
        .map(|prefix| prefix.trim().to_lowercase())
        .filter(|prefix| !prefix.is_empty())
        .collect();
    let panel_opacity = match input.panel_opacity {
        Some(written) => written
            .trim()
            .parse()
            .ok()
            .filter(|percent| (0.0..=100.0).contains(percent))
            .ok_or_else(|| {
                LookError::new(
                    "panel_opacity_out_of_range",
                    "the panel opacity is a number from 0 to 100",
                )
            })?,
        None => defaults.panel_opacity,
    };
    let row_spacing = match input.row_spacing {
        Some(written) => written
            .trim()
            .parse()
            .ok()
            .filter(|percent| (90..=300).contains(percent))
            .ok_or_else(|| {
                LookError::new(
                    "row_spacing_out_of_range",
                    "the row spacing is a whole number from 90 to 300",
                )
            })?,
        None => defaults.row_spacing,
    };
    let heading_size = match input.heading_size {
        Some(written) => written
            .trim()
            .parse()
            .ok()
            .filter(|percent| (80..=200).contains(percent))
            .ok_or_else(|| {
                LookError::new(
                    "heading_size_out_of_range",
                    "the heading size is a whole number from 80 to 200",
                )
            })?,
        None => defaults.heading_size,
    };
    let date_weight = weight(
        "date_weight_unknown",
        "the date weight",
        input.date_weight,
        defaults.date_weight,
    )?;
    Ok(Look {
        area,
        font,
        colour1: colour(
            "invalid_colour_colour1",
            "colour 1",
            input.colour1,
            defaults.colour1,
        )?,
        colour2: colour(
            "invalid_colour_colour2",
            "colour 2",
            input.colour2,
            defaults.colour2,
        )?,
        text_colour: colour(
            "invalid_colour_text",
            "the text colour",
            input.text_colour,
            defaults.text_colour,
        )?,
        team_prefixes,
        panel_colour: colour(
            "invalid_colour_panel",
            "the panel colour",
            input.panel_colour,
            defaults.panel_colour,
        )?,
        panel_opacity,
        opponent_weight,
        row_spacing,
        heading_size,
        date_weight,
        auto_adjust: input.auto_adjust,
        area_many,
        given: Given::default(),
    })
}

fn area(written: &str) -> Option<Area> {
    let numbers: Vec<f32> = written
        .split(',')
        .map(|number| number.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    let [left, top, width, height] = numbers[..] else {
        return None;
    };
    // Each of these is false for a number that is not one
    let inside = |from: f32, length: f32| from >= 0.0 && length > 0.0 && from + length <= 100.0;
    (inside(left, width) && inside(top, height)).then_some(Area {
        left,
        top,
        width,
        height,
    })
}

fn weight(
    reason: &'static str,
    name: &str,
    written: Option<&str>,
    default: Weight,
) -> Result<Weight, LookError> {
    match written.map(str::trim) {
        Some("regular") => Ok(Weight::Regular),
        Some("semibold") => Ok(Weight::SemiBold),
        Some("bold") => Ok(Weight::Bold),
        Some(_) => Err(LookError::new(
            reason,
            format!("{name} is regular, semibold or bold"),
        )),
        None => Ok(default),
    }
}

fn colour(
    reason: &'static str,
    name: &str,
    written: Option<&str>,
    default: String,
) -> Result<String, LookError> {
    match written {
        Some(written) => parse_hex(written).ok_or_else(|| {
            LookError::new(
                reason,
                format!("{name} is not a colour: write it like #f4a582"),
            )
        }),
        None => Ok(default),
    }
}

// parse_hex, luminance and contrast are copies from the server's theme.rs,
// which a tile may not depend on

fn parse_hex(colour: &str) -> Option<String> {
    let digits = colour.strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| colour.to_ascii_lowercase())
}

/// The relative luminance of a `#rrggbb` colour, as WCAG defines it.
fn luminance(colour: &str) -> f64 {
    let channel = |from: usize| {
        let value = f64::from(u8::from_str_radix(&colour[from..from + 2], 16).unwrap_or(0)) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The colour of a team's chip.
pub fn chip_colour<'a>(look: &'a Look, team: &str) -> &'a str {
    let team = team.trim().to_lowercase();
    let first = look
        .team_prefixes
        .iter()
        .any(|prefix| team.starts_with(prefix.as_str()));
    if first {
        &look.colour1
    } else {
        &look.colour2
    }
}

/// The colour of the text on a chip of this colour.
pub fn chip_text(background: &str) -> &'static str {
    let [white, dark] = CHIP_TEXT;
    if contrast(background, white) >= contrast(background, dark) {
        white
    } else {
        dark
    }
}
