//! The picture: an SVG with the background and the list, drawn to PNG.

use std::fmt::Write;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::NaiveDateTime;
use resvg::usvg::{self, fontdb, FontdbResolver};
use resvg::{tiny_skia, usvg::Transform};

use super::auto;
use super::layout::{layout, Block, Item, Layout, Rect, Refused, RowStyle, Side, TOO_MANY};
use super::look::{chip_colour, chip_text, Area, Font, Look, Weight};
use super::names::{weekday, Language};
use super::rows::{Day, Row};
use super::template::Templates;
use super::texts;

#[cfg(test)]
mod tests;

/// Regular, SemiBold and bold of each font of the look; Bebas Neue has no
/// SemiBold.
const FONTS: [&[u8]; 17] = [
    include_bytes!("../../fonts/Inter-Regular.ttf"),
    include_bytes!("../../fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../fonts/Inter-Bold.ttf"),
    include_bytes!("../../fonts/Montserrat-Regular.ttf"),
    include_bytes!("../../fonts/Montserrat-SemiBold.ttf"),
    include_bytes!("../../fonts/Montserrat-Bold.ttf"),
    include_bytes!("../../fonts/Oswald-Regular.ttf"),
    include_bytes!("../../fonts/Oswald-SemiBold.ttf"),
    include_bytes!("../../fonts/Oswald-Bold.ttf"),
    include_bytes!("../../fonts/RobotoCondensed-Regular.ttf"),
    include_bytes!("../../fonts/RobotoCondensed-SemiBold.ttf"),
    include_bytes!("../../fonts/RobotoCondensed-Bold.ttf"),
    include_bytes!("../../fonts/BebasNeue-Regular.ttf"),
    include_bytes!("../../fonts/BebasNeue-Bold.ttf"),
    include_bytes!("../../fonts/TitilliumWeb-Regular.ttf"),
    include_bytes!("../../fonts/TitilliumWeb-SemiBold.ttf"),
    include_bytes!("../../fonts/TitilliumWeb-Bold.ttf"),
];

/// The fonts the tile can draw with: those bundled with it, and no other.
pub fn fontdb() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for font in FONTS {
        db.load_font_data(font.to_vec());
    }
    db
}

/// The sizes of the text of a row, in parts of the shorter side of the
/// background.
const SIZES: (f32, f32) = (0.016, 0.045);

/// Why there is no picture.
#[derive(Debug)]
pub enum NotDrawn {
    /// There are too many rows for the area.
    TooMany,
    /// The row of this game is wider than the area.
    TooWide { game: Game, row: String, side: Side },
    /// The drawing failed, for this cause.
    Failed(String),
}

impl NotDrawn {
    /// What the command line says.
    pub fn message(self) -> String {
        match self {
            NotDrawn::TooMany => TOO_MANY.to_string(),
            NotDrawn::TooWide { game, row, side } => {
                let side = side.word();
                let game = game.name;
                format!(
                    "the text of {game} is too wide for the area: give a shorter name with \
                     --name {row}:{side}=<name>, untick the game, make the area wider, choose a \
                     narrower font, or leave the club's name off the team with the source's \
                     Team suffix"
                )
            }
            NotDrawn::Failed(cause) => cause,
        }
    }
}

impl From<&str> for NotDrawn {
    fn from(cause: &str) -> Self {
        NotDrawn::Failed(cause.to_string())
    }
}

/// A game whose row a message is about.
#[derive(Debug, Clone)]
pub struct Game {
    /// When it starts, local time.
    pub at: NaiveDateTime,
    pub teams: String,
    /// As [`named`] has it in the language it was drawn in.
    pub name: String,
}

impl Game {
    fn of(day: &Day, row: &Row, language: Language) -> Game {
        let teams: Vec<&str> = row
            .chips
            .iter()
            .chain(&row.host)
            .chain(&row.opponent)
            .map(|team| team.trim())
            .collect();
        let at = day.date.and_time(row.starts_at.time());
        let teams = teams.join(" – ");
        let name = named(at, &teams, language);
        Game { at, teams, name }
    }
}

/// A game as a message names it, such as `Saturday 10:00 P12 – North IF`,
/// with the day and time as `language` writes them within a sentence.
pub fn named(at: NaiveDateTime, teams: &str, language: Language) -> String {
    let time = at.format("%H:%M").to_string();
    format!(
        "{} {teams}",
        (texts::of(language).day_at)(weekday(at.date(), language), &time)
    )
}

/// The days drawn on the background, as a PNG of the background's size.
pub fn render_png(
    days: &[Day],
    look: &Look,
    templates: &Templates,
    background: &[u8],
    content_type: &str,
    language: Language,
) -> Result<Vec<u8>, NotDrawn> {
    const UNREADABLE: &str = "the background could not be read as a picture";
    let size = imagesize::blob_size(background).map_err(|_| UNREADABLE)?;
    let (width, height) = (size.width as u32, size.height as u32);
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(UNREADABLE)?;

    let db = Arc::new(fontdb());
    let measure = measure(&db, look.font);
    let blocks: Vec<Block> = days
        .iter()
        .map(|day| Block {
            heading: templates.heading_parts(day.date, language),
            rows: &day.rows,
        })
        .collect();
    let layout =
        lay_out(&blocks, look, (width, height), &measure).map_err(|refused| match refused {
            Refused::TooMany => NotDrawn::TooMany,
            Refused::TooWide { block, row, side } => {
                let day = &days[block];
                NotDrawn::TooWide {
                    game: Game::of(day, &day.rows[row], language),
                    row: day.rows[row].id.clone(),
                    side,
                }
            }
        })?;

    let picture = format!("data:{content_type};base64,{}", STANDARD.encode(background));
    let fonts = db.clone();
    let resolvers = usvg::Resolvers {
        font: &FontdbResolver::new(move || fonts),
        ..usvg::Resolvers::default()
    };
    let draw = |layout: &Layout, pixmap: &mut tiny_skia::Pixmap| {
        let svg = svg(layout, look, &picture, (width, height));
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers)
            .map_err(|_| "could not draw the picture")?;
        resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());
        Ok::<_, &str>(())
    };
    // resvg leaves out a picture it cannot decode, and says nothing: the
    // background on its own then draws nothing at all
    let alone = Layout {
        size: 0.0,
        items: Vec::new(),
        panel: None,
    };
    draw(&alone, &mut pixmap)?;
    if pixmap.data().iter().all(|byte| *byte == 0) {
        return Err("the background could not be decoded".into());
    }
    pixmap.fill(tiny_skia::Color::TRANSPARENT);
    draw(&layout, &mut pixmap)?;
    pixmap
        .encode_png()
        .map_err(|_| "could not write the picture".into())
}

/// The list laid out on a picture of this size, as the look has it.
fn lay_out(
    blocks: &[Block],
    look: &Look,
    (width, height): (u32, u32),
    measure: &dyn Fn(&str, Weight, f32) -> f32,
) -> Result<Layout, Refused> {
    let short = width.min(height) as f32;
    let rows = blocks.iter().map(|block| block.rows.len()).sum();
    let (spacing, heading_size) = auto::sizes(look, rows);
    layout(
        blocks,
        list_area(auto::area(look, rows), (width, height)),
        look.panel_opacity > 0.0,
        RowStyle {
            opponent: look.font.weight(look.opponent_weight),
            spacing,
            heading_size,
            date: look.font.weight(look.date_weight),
            centred: look.auto_adjust,
        },
        (short * SIZES.0, short * SIZES.1),
        measure,
    )
}

/// The list area in pixels on a picture of this size.
fn list_area(area: Area, (width, height): (u32, u32)) -> Rect {
    let (width, height) = (width as f32, height as f32);
    Rect {
        x: width * area.left / 100.0,
        y: height * area.top / 100.0,
        width: width * area.width / 100.0,
        height: height * area.height / 100.0,
    }
}

/// The width of a text in the font, from the advances of its glyphs. A
/// character the font lacks counts as a square.
fn measure(db: &fontdb::Database, font: Font) -> impl Fn(&str, Weight, f32) -> f32 + '_ {
    let face = |weight: Weight| {
        db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(font.family())],
            weight: fontdb::Weight(weight.number()),
            ..fontdb::Query::default()
        })
    };
    // In the order of `Weight`
    let faces = [Weight::Regular, Weight::SemiBold, Weight::Bold].map(face);
    move |text, weight: Weight, size| {
        let width = faces[weight as usize].and_then(|id| {
            db.with_face_data(id, |data, index| {
                let face = ttf_parser::Face::parse(data, index).ok()?;
                let em = f32::from(face.units_per_em());
                let advance = |letter| {
                    let glyph = face.glyph_index(letter)?;
                    face.glyph_hor_advance(glyph).map(f32::from)
                };
                let units: f32 = text.chars().map(|c| advance(c).unwrap_or(em)).sum();
                Some(units / em * size)
            })?
        });
        width.unwrap_or_else(|| text.chars().count() as f32 * size)
    }
}

/// The picture as SVG: the background, the panel, then what the layout places.
fn svg(layout: &Layout, look: &Look, background: &str, (width, height): (u32, u32)) -> String {
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
<image width="{width}" height="{height}" preserveAspectRatio="none" href="{background}"/>
"#
    );
    if let Some(Rect {
        x,
        y,
        width,
        height,
    }) = layout.panel
    {
        let colour = &look.panel_colour;
        let opacity = look.panel_opacity / 100.0;
        let radius = layout.size * 0.5;
        let _ = writeln!(
            svg,
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{radius}" fill="{colour}" fill-opacity="{opacity}"/>"#
        );
    }
    let family = look.font.family();
    let text = |svg: &mut String,
                x: &f32,
                y: &f32,
                size: &f32,
                weight: Weight,
                fill: &str,
                text: &str| {
        let weight = weight.number();
        // A run of a heading starts or ends with a space, which SVG drops
        let space = if text.trim() == text {
            ""
        } else {
            r#" xml:space="preserve""#
        };
        let text = escaped(text);
        let _ = writeln!(
            svg,
            r#"<text x="{x}" y="{y}" font-family="'{family}'" font-weight="{weight}" font-size="{size}" fill="{fill}"{space}>{text}</text>"#
        );
    };
    for item in &layout.items {
        match item {
            Item::Text {
                x,
                y,
                size,
                weight,
                text: written,
            } => text(&mut svg, x, y, size, *weight, &look.text_colour, written),
            Item::Chip {
                x,
                y,
                width,
                height,
                size,
                text_x,
                baseline,
                team,
            } => {
                let colour = chip_colour(look, team);
                let radius = size * 0.25;
                let _ = writeln!(
                    svg,
                    r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{radius}" fill="{colour}"/>"#
                );
                text(
                    &mut svg,
                    text_x,
                    baseline,
                    size,
                    Weight::Bold,
                    chip_text(colour),
                    team,
                );
            }
        }
    }
    svg.push_str("</svg>");
    svg
}

/// The text as XML takes it.
fn escaped(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .fold(String::new(), |mut escaped, c| {
            match c {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                c => escaped.push(c),
            }
            escaped
        })
}
