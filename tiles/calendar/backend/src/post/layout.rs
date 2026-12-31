//! Where everything of the list goes, and how large.

use super::look::Weight;
use super::rows::Row;
use super::template::Part;

#[cfg(test)]
mod tests;

pub const TOO_MANY: &str = "too many games for the area: untick some or make the area bigger";

/// Why a list is not laid out, at the smallest size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refused {
    /// The rows do not fit the area: there are too many of them, or a heading
    /// is too wide.
    TooMany,
    /// This row of this block is wider than the area, and this name is the
    /// one to shorten.
    TooWide {
        block: usize,
        row: usize,
        side: Side,
    },
}

/// A side of a row: our team, or whom it meets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Home,
    Away,
}

impl Side {
    /// As the routes and the command line write it.
    pub fn word(self) -> &'static str {
        match self {
            Side::Home => "home",
            Side::Away => "away",
        }
    }
}

/// A rectangle in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A day of the list: its heading and its rows.
pub struct Block<'a> {
    pub heading: Vec<Part>,
    pub rows: &'a [Row],
}

/// How the rows of the games are set.
#[derive(Debug, Clone, Copy)]
pub struct RowStyle {
    /// The weight of the opponents' names.
    pub opponent: Weight,
    /// The height of a row, in percent of the usual one.
    pub spacing: u16,
    /// The size of the day headings, in percent of the usual one.
    pub heading_size: u16,
    /// The weight of the headings' text other than the weekday.
    pub date: Weight,
    /// Whether the list is in the middle of the area, not at its top.
    pub centred: bool,
}

/// Headings and rows at their usual sizes.
impl From<Weight> for RowStyle {
    fn from(opponent: Weight) -> RowStyle {
        RowStyle {
            opponent,
            spacing: 100,
            heading_size: 100,
            date: Weight::Bold,
            centred: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Item {
    /// Text with its left end and baseline.
    Text {
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        text: String,
    },
    /// The box of a team, with the team's name inside.
    Chip {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        size: f32,
        text_x: f32,
        baseline: f32,
        team: String,
    },
}

#[derive(Debug, PartialEq)]
pub struct Layout {
    /// The size of the text of the rows.
    pub size: f32,
    pub items: Vec<Item>,
    /// The rectangle behind the list, when it has one.
    pub panel: Option<Rect>,
}

/// The layout at the largest size, from `max` down to `min`, at which every
/// day and row fits the area. With a `panel` behind the list, a padding is
/// kept inside the area. A centred list has as much of the area above it, or
/// its panel, as below. `measure` gives the width of a text.
pub fn layout(
    blocks: &[Block],
    area: Rect,
    panel: bool,
    style: impl Into<RowStyle>,
    (min, max): (f32, f32),
    measure: &dyn Fn(&str, Weight, f32) -> f32,
) -> Result<Layout, Refused> {
    let style = style.into();
    let mut size = max.max(min);
    loop {
        let padding = if panel { size * PANEL_PADDING } else { 0.0 };
        let placed = place(blocks, inset(area, padding), size, style, measure);
        match placed {
            Err(refused) if size <= min => return Err(refused),
            Err(_) => size = (size * 0.97).max(min),
            Ok((mut items, bottom)) => {
                let height = bottom + padding - area.y;
                let down = if style.centred {
                    (area.height - height) / 2.0
                } else {
                    0.0
                };
                for item in &mut items {
                    lower(item, down);
                }
                let panel = panel.then_some(Rect {
                    y: area.y + down,
                    height,
                    ..area
                });
                return Ok(Layout { size, items, panel });
            }
        }
    }
}

// Everything is in proportion to the size of the text of a row
const HEADING_SIZE: f32 = 1.25;
const HEADING_HEIGHT: f32 = 1.9;
const ROW_HEIGHT: f32 = 1.65;
const DAY_GAP: f32 = 0.8;
const CHIP_HEIGHT: f32 = 1.35;
const CHIP_PADDING: f32 = 0.4;
const SPACE: f32 = 0.45;
/// From the middle of a line down to its baseline.
const BASELINE: f32 = 0.36;
/// From the edge of the panel to the list.
const PANEL_PADDING: f32 = 0.8;

/// The area without a border of this width.
fn inset(area: Rect, by: f32) -> Rect {
    Rect {
        x: area.x + by,
        y: area.y + by,
        width: area.width - 2.0 * by,
        height: area.height - 2.0 * by,
    }
}

/// Moves the item this far down.
fn lower(item: &mut Item, by: f32) {
    match item {
        Item::Text { y, .. } => *y += by,
        Item::Chip { y, baseline, .. } => {
            *y += by;
            *baseline += by;
        }
    }
}

/// The heading as runs of text of one weight each: the weekday in bold, the
/// rest in `date`.
fn runs(heading: &[Part], date: Weight) -> Vec<(Weight, String)> {
    let mut runs: Vec<(Weight, String)> = Vec::new();
    for part in heading {
        let weight = if part.weekday { Weight::Bold } else { date };
        match runs.last_mut() {
            Some((last, text)) if *last == weight => text.push_str(&part.text),
            _ => runs.push((weight, part.text.clone())),
        }
    }
    runs
}

fn time(row: &Row) -> String {
    row.starts_at.format("%H:%M").to_string()
}

/// Everything at this size and where the list ends, or why it does not fit the
/// area.
fn place(
    blocks: &[Block],
    area: Rect,
    size: f32,
    style: RowStyle,
    measure: &dyn Fn(&str, Weight, f32) -> f32,
) -> Result<(Vec<Item>, f32), Refused> {
    // The times make a column, so that the teams line up
    let times = blocks.iter().flat_map(|block| block.rows);
    let time_width = times
        .map(|row| measure(&time(row), Weight::Bold, size))
        .fold(0.0, f32::max);
    let right = area.x + area.width;
    let mut items = Vec::new();
    let mut widest = right;
    // The first row that is wider than the area
    let mut too_wide = None;
    let mut top = area.y;
    let text = |x, y, size, weight, text: &str| Item::Text {
        x,
        y,
        size,
        weight,
        text: text.to_string(),
    };
    for (at, block) in blocks.iter().enumerate() {
        if at > 0 {
            top += size * DAY_GAP;
        }
        let scale = f32::from(style.heading_size) / 100.0;
        let heading = size * HEADING_SIZE * scale;
        let height = size * HEADING_HEIGHT * scale;
        let baseline = top + height / 2.0 + heading * BASELINE;
        let mut x = area.x;
        for (weight, run) in runs(&block.heading, style.date) {
            items.push(text(x, baseline, heading, weight, &run));
            x += measure(&run, weight, heading);
        }
        widest = widest.max(x);
        top += height;

        for (number, row) in block.rows.iter().enumerate() {
            let height = size * ROW_HEIGHT * f32::from(style.spacing) / 100.0;
            let baseline = top + height / 2.0 + size * BASELINE;
            let mut x = area.x;
            items.push(text(x, baseline, size, Weight::Bold, &time(row)));
            x += time_width + size * SPACE;
            let chip = |x: f32, team: &str| {
                let width = measure(team, Weight::Bold, size) + 2.0 * size * CHIP_PADDING;
                let item = Item::Chip {
                    x,
                    y: top + (height - size * CHIP_HEIGHT) / 2.0,
                    width,
                    height: size * CHIP_HEIGHT,
                    size,
                    text_x: x + size * CHIP_PADDING,
                    baseline,
                    team: team.to_string(),
                };
                (item, x + width)
            };
            let mut chips = row.chips.iter();
            // The widths of the two names, and whether the home one alone is
            // past the edge
            let (mut home, mut away) = (0.0, 0.0);
            let mut home_past = false;
            if let Some(team) = chips.next() {
                let (item, end) = chip(x, team);
                home = end - x;
                home_past = end > right;
                items.push(item);
                x = end;
            }
            // Another club's name is plain text, not a chip
            if let Some(host) = &row.host {
                items.push(text(x, baseline, size, style.opponent, host));
                home = measure(host, style.opponent, size);
                x += home;
                home_past = x > right;
            }
            let second = chips.next();
            // A side that the game has not leaves no dash
            let first = !row.chips.is_empty() || row.host.is_some();
            if first && (second.is_some() || row.opponent.is_some()) {
                x += size * SPACE;
                items.push(text(x, baseline, size, Weight::Regular, "–"));
                x += measure("–", Weight::Regular, size) + size * SPACE;
            }
            if let Some(team) = second {
                let (item, end) = chip(x, team);
                away = end - x;
                items.push(item);
                x = end;
            } else if let Some(opponent) = &row.opponent {
                items.push(text(x, baseline, size, style.opponent, opponent));
                away = measure(opponent, style.opponent, size);
                x += away;
            }
            if x > right {
                // Shortening the wider name is what helps most
                let side = if home_past || home > away {
                    Side::Home
                } else {
                    Side::Away
                };
                too_wide.get_or_insert(Refused::TooWide {
                    block: at,
                    row: number,
                    side,
                });
            }
            top += height;
        }
    }
    if let Some(refused) = too_wide {
        Err(refused)
    } else if widest > right || top > area.y + area.height {
        Err(Refused::TooMany)
    } else {
        Ok((items, top))
    }
}
