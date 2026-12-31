use chrono::DateTime;

use super::*;
use crate::post::look::Weight;
use crate::post::names::Language;
use crate::post::template::Templates;

const AREA: Rect = Rect {
    x: 500.0,
    y: 100.0,
    width: 400.0,
    height: 600.0,
};

/// Every character is half as wide as the text is high.
fn measure(text: &str, _weight: Weight, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.5
}

/// The heading of the default day template.
fn saturday() -> Vec<Part> {
    vec![part("Saturday", true), part(" 6 Feb", false)]
}

fn part(text: &str, weekday: bool) -> Part {
    Part {
        text: text.to_string(),
        weekday,
    }
}

fn rows(count: usize) -> Vec<Row> {
    let row = || Row {
        id: "1".to_string(),
        starts_at: DateTime::parse_from_rfc3339("2027-02-06T10:00:00+01:00").unwrap(),
        venue: "Sport Hall".to_string(),
        host: None,
        opponent: Some("North IF".to_string()),
        chips: vec!["P12".to_string()],
        series: None,
    };
    (0..count).map(|_| row()).collect()
}

/// The size of the list of `count` rows, and whether all of it is inside the
/// area; or why it is refused.
fn laid_out(count: usize) -> Result<(f32, bool), Refused> {
    let rows = rows(count);
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let layout = layout(
        &[block],
        AREA,
        false,
        Weight::Regular,
        (10.0, 40.0),
        &measure,
    )?;
    let inside = layout.items.iter().all(|item| {
        let (left, right, bottom) = match item {
            Item::Text {
                x,
                y,
                size,
                weight,
                text,
            } => (*x, x + measure(text, *weight, *size), *y),
            Item::Chip {
                x,
                y,
                width,
                height,
                ..
            } => (*x, x + width, y + height),
        };
        left >= AREA.x && right <= AREA.x + AREA.width && bottom <= AREA.y + AREA.height
    });
    Ok((layout.size, inside))
}

#[test]
fn the_text_shrinks_as_rows_are_added_and_too_many_are_refused() {
    let (few, few_inside) = laid_out(3).unwrap();
    let (many, many_inside) = laid_out(20).unwrap();

    assert_eq!(
        (few > many, few_inside, many_inside, laid_out(60)),
        (true, true, true, Err(Refused::TooMany))
    );
}

/// The least distance from the list to the left, top, right and bottom of the
/// area, in parts of the size of the text.
fn margins(count: usize, panel: bool) -> [f32; 4] {
    let mut rows = rows(count);
    for row in &mut rows {
        row.opponent = Some("Northern Harbour IF".to_string());
    }
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let layout = layout(
        &[block],
        AREA,
        panel,
        Weight::Regular,
        (10.0, 40.0),
        &measure,
    )
    .unwrap();
    let mut margins = [f32::MAX; 4];
    for item in &layout.items {
        let (left, top, right, bottom) = match item {
            Item::Text {
                x,
                y,
                size,
                weight,
                text,
            } => (*x, y - size, x + measure(text, *weight, *size), *y),
            Item::Chip {
                x,
                y,
                width,
                height,
                ..
            } => (*x, *y, x + width, y + height),
        };
        let distances = [
            left - AREA.x,
            top - AREA.y,
            AREA.x + AREA.width - right,
            AREA.y + AREA.height - bottom,
        ];
        for (margin, distance) in margins.iter_mut().zip(distances) {
            *margin = margin.min(distance / layout.size);
        }
    }
    margins
}

#[test]
fn with_a_panel_the_list_keeps_a_padding_inside_the_area() {
    let padded = [3, 20].map(|count| margins(count, true));
    let touching = margins(3, false)[0];

    assert_eq!(
        (
            padded.map(|list| list.iter().all(|margin| *margin >= 0.79)),
            touching
        ),
        ([true, true], 0.0),
        "{padded:?}"
    );
}

/// The layout of `count` rows at the size 10, with a panel.
fn with_panel(count: usize) -> Layout {
    let rows = rows(count);
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    layout(
        &[block],
        AREA,
        true,
        Weight::Regular,
        (10.0, 10.0),
        &measure,
    )
    .unwrap()
}

#[test]
fn the_panel_starts_at_the_top_of_the_area_and_ends_a_padding_below_the_last_row() {
    let panel = with_panel(3).panel.unwrap();
    // A padding, the heading, three rows and a padding again
    let height: f32 = 8.0 + 19.0 + 3.0 * 16.5 + 8.0;

    assert_eq!(
        (panel.y, (panel.height - height).abs() < 0.01),
        (AREA.y, true),
        "{panel:?}"
    );
}

#[test]
fn the_panel_gets_taller_with_more_games_and_shorter_with_fewer() {
    let [few, some, more] = [2, 4, 6].map(|count| with_panel(count).panel.unwrap().height);

    assert!(few < some && some < more, "{few} {some} {more}");
}

/// The layout of `count` rows at the size 10, with this row spacing.
fn spaced(count: usize, spacing: u16, panel: bool) -> Layout {
    let rows = rows(count);
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let style = RowStyle {
        spacing,
        ..Weight::Regular.into()
    };
    layout(&[block], AREA, panel, style, (10.0, 10.0), &measure).unwrap()
}

/// The baselines of the opponents, one for each row.
fn row_baselines(layout: &Layout) -> Vec<f32> {
    layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { y, text, .. } if text == "North IF" => Some(*y),
            _ => None,
        })
        .collect()
}

#[test]
fn at_a_row_spacing_of_150_the_rows_are_half_again_as_far_apart() {
    let [usual, wide] = [100, 150].map(|spacing| {
        let baselines = row_baselines(&spaced(2, spacing, false));
        baselines[1] - baselines[0]
    });

    assert!((wide - 1.5 * usual).abs() < 0.01, "{usual} {wide}");
}

#[test]
fn the_chip_stays_in_the_middle_of_its_row_at_any_spacing() {
    // How far the middle of each chip is from the middle of its row, which
    // is what the baseline of the row is set from
    let off = [90, 100, 300].map(|spacing| {
        let layout = spaced(2, spacing, false);
        let chips = layout.items.iter().filter_map(|item| match item {
            Item::Chip { y, height, .. } => Some(y + height / 2.0),
            _ => None,
        });
        chips
            .zip(row_baselines(&layout))
            .map(|(middle, baseline)| (baseline - middle - 10.0 * BASELINE).abs())
            .fold(0.0, f32::max)
    });

    assert!(off.iter().all(|off| *off < 0.01), "{off:?}");
}

#[test]
fn at_another_row_spacing_the_panel_still_ends_a_padding_below_the_last_row() {
    let panel = spaced(3, 150, true).panel.unwrap();
    // A padding, the heading, three rows and a padding again
    let height: f32 = 8.0 + 19.0 + 3.0 * 24.75 + 8.0;

    assert!((panel.height - height).abs() < 0.01, "{panel:?}");
}

#[test]
fn at_the_smallest_row_spacing_the_chips_of_neighbouring_rows_do_not_overlap() {
    let layout = spaced(3, 90, false);
    let chips: Vec<(f32, f32)> = layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Chip { y, height, .. } => Some((*y, y + height)),
            _ => None,
        })
        .collect();

    assert!(
        chips.windows(2).all(|pair| pair[0].1 <= pair[1].0),
        "{chips:?}"
    );
}

/// The size of the heading and the baseline of the first row, at the size 10
/// with this heading size.
fn headed(heading_size: u16) -> (f32, f32) {
    let rows = rows(1);
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let style = RowStyle {
        heading_size,
        ..Weight::Regular.into()
    };
    let layout = layout(&[block], AREA, false, style, (10.0, 10.0), &measure).unwrap();
    let size = layout.items.iter().find_map(|item| match item {
        Item::Text { size, text, .. } if text == "Saturday 6 Feb" => Some(*size),
        _ => None,
    });
    (size.unwrap(), row_baselines(&layout)[0])
}

#[test]
fn at_a_heading_size_of_140_the_heading_is_larger_and_the_first_row_lower() {
    let ((usual, row), (large, lower)) = (headed(100), headed(140));
    // The heading's line, 19 at the size 10, grows with it
    let drop = lower - row;

    assert!(
        (large - 1.4 * usual).abs() < 0.01 && (drop - 0.4 * 19.0).abs() < 0.01,
        "{usual} {large} {drop}"
    );
}

/// The text, weight and left end of each run of the heading.
fn heading_runs(heading: Vec<Part>, date: Weight) -> Vec<(String, Weight, f32)> {
    let block = Block { heading, rows: &[] };
    let style = RowStyle {
        date,
        ..Weight::Regular.into()
    };
    let layout = layout(&[block], AREA, false, style, (10.0, 10.0), &measure).unwrap();
    layout
        .items
        .into_iter()
        .filter_map(|item| match item {
            Item::Text {
                x, weight, text, ..
            } => Some((text, weight, x)),
            Item::Chip { .. } => None,
        })
        .collect()
}

#[test]
fn a_regular_date_is_a_run_of_its_own_after_the_bold_weekday() {
    let weekday = measure("Saturday", Weight::Bold, 10.0 * HEADING_SIZE);

    assert_eq!(
        heading_runs(saturday(), Weight::Regular),
        [
            ("Saturday".to_string(), Weight::Bold, AREA.x),
            (" 6 Feb".to_string(), Weight::Regular, AREA.x + weekday),
        ]
    );
}

#[test]
fn a_heading_without_a_weekday_is_all_in_the_date_weight() {
    let day = chrono::NaiveDate::from_ymd_opt(2027, 2, 6).unwrap();
    let heading = Templates::new(
        Language::English,
        None,
        None,
        Some("Games {day}/{monthnum}"),
    )
    .unwrap()
    .heading_parts(day, Language::English);

    assert_eq!(
        heading_runs(heading, Weight::Regular),
        [("Games 6/2".to_string(), Weight::Regular, AREA.x)]
    );
}

/// The size of a list whose heading is far wider than its row, or why it is
/// refused.
fn long_heading(heading_size: u16) -> Result<f32, Refused> {
    let rows = rows(1);
    let block = Block {
        heading: vec![part("Saturday", true), part(&" 6 Feb".repeat(7), false)],
        rows: &rows,
    };
    let style = RowStyle {
        heading_size,
        date: Weight::Regular,
        ..Weight::Regular.into()
    };
    layout(&[block], AREA, false, style, (10.0, 40.0), &measure).map(|layout| layout.size)
}

#[test]
fn the_text_shrinks_until_all_runs_of_the_widest_heading_fit() {
    // 50 characters, each half as wide as the heading is high
    let size = long_heading(100).unwrap();
    let width = 50.0 * 0.5 * size * HEADING_SIZE;

    assert_eq!(
        (width <= AREA.width, long_heading(200)),
        (true, Err(Refused::TooMany)),
        "{size}"
    );
}

/// The side refused when this team meets this opponent.
fn too_wide_side(team: &str, opponent: &str) -> Result<(), Refused> {
    let mut rows = rows(1);
    rows[0].chips = vec![team.to_string()];
    rows[0].opponent = Some(opponent.to_string());
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    layout(
        &[block],
        AREA,
        false,
        Weight::Regular,
        (20.0, 20.0),
        &measure,
    )
    .map(|_| ())
}

#[test]
fn the_wider_name_is_refused_also_when_the_home_name_alone_fits() {
    // At a size of 20 a letter is 10 wide: the row is too wide either way
    let (long, short) = ("Northern Harbour Yellow Boys", "South Basket");
    let refused = |side| {
        Err(Refused::TooWide {
            block: 0,
            row: 0,
            side,
        })
    };

    assert_eq!(
        (too_wide_side(long, short), too_wide_side(short, long)),
        (refused(Side::Home), refused(Side::Away))
    );
}

#[test]
fn a_game_without_one_of_our_teams_is_drawn_without_a_dash() {
    let mut rows = rows(1);
    rows[0].chips = Vec::new();
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let layout = layout(
        &[block],
        AREA,
        false,
        Weight::Regular,
        (10.0, 40.0),
        &measure,
    )
    .unwrap();
    let texts: Vec<&str> = layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            Item::Chip { .. } => None,
        })
        .collect();

    assert_eq!(texts, ["Saturday 6 Feb", "10:00", "North IF"]);
}

#[test]
fn a_game_without_one_of_our_teams_is_drawn_with_both_clubs_and_a_dash() {
    let mut rows = rows(1);
    rows[0].chips = Vec::new();
    rows[0].host = Some("South BK".to_string());
    let block = Block {
        heading: saturday(),
        rows: &rows,
    };
    let layout = layout(
        &[block],
        AREA,
        false,
        Weight::Regular,
        (10.0, 40.0),
        &measure,
    )
    .unwrap();
    let texts: Vec<&str> = layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            Item::Chip { .. } => None,
        })
        .collect();

    assert_eq!(
        texts,
        ["Saturday 6 Feb", "10:00", "South BK", "–", "North IF"]
    );
}
