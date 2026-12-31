use super::*;
use crate::post::look::{validate, Font, LookInput};
use crate::post::names::Language;
use crate::post::rows::Row;
use crate::post::saved::Fields;
use crate::post::template::Templates;

#[test]
fn the_font_database_holds_the_bundled_fonts_and_no_other() {
    let db = fontdb();
    let mut faces: Vec<(String, u16)> = db
        .faces()
        .map(|face| (face.families[0].0.clone(), face.weight.0))
        .collect();
    faces.sort();
    let mut bundled: Vec<(String, u16)> = Font::ALL
        .iter()
        .flat_map(|font| [400, 600, 700].map(|weight| (font.family().to_string(), weight)))
        // Bebas Neue has no SemiBold
        .filter(|face| *face != ("Bebas Neue".to_string(), 600))
        .collect();
    bundled.sort();

    assert_eq!(faces, bundled);
}

/// The SVG of a list of one game, on a picture of 1000 by 500.
fn one_game(look: &Look) -> Result<String, String> {
    let rows = [Row {
        id: "1".to_string(),
        starts_at: chrono::DateTime::parse_from_rfc3339("2027-02-06T10:00:00+01:00").unwrap(),
        venue: "Sport Hall".to_string(),
        host: None,
        opponent: Some("North IF".to_string()),
        chips: vec!["P12".to_string()],
        series: None,
    }];
    let block = Block {
        heading: Templates::new(Language::Swedish, None, None, None)
            .unwrap()
            .heading_parts(rows[0].starts_at.date_naive(), Language::English),
        rows: &rows,
    };
    let db = fontdb();
    let measure = measure(&db, look.font);
    let layout =
        lay_out(&[block], look, (1000, 500), &measure).map_err(|why| format!("{why:?}"))?;
    Ok(svg(&layout, look, "bg", (1000, 500)))
}

#[test]
fn a_panel_of_the_areas_left_and_width_is_under_the_text_unless_its_opacity_is_0() {
    let panel = |opacity| {
        let look = validate(LookInput {
            area: Some("50,10,40,80"),
            panel_colour: Some("#102030"),
            panel_opacity: Some(opacity),
            ..LookInput::default()
        });
        one_game(&look.unwrap()).unwrap()
    };
    let shown = panel("60");
    let (before_text, _) = shown.split_once("<text").unwrap();

    assert_eq!(
        (
            before_text.contains(r#"<rect x="500" y="50" width="400" height=""#),
            // The radius is half the size of the text of a row
            before_text.contains(r##"rx="11.25" fill="#102030" fill-opacity="0.6"/>"##),
            panel("0").contains(r##"fill="#102030""##),
        ),
        (true, true, false),
        "{shown}"
    );
}

/// The weight the opponent of a game is drawn in, with this font and setting.
fn opponent_weight(font: &str, weight: Option<&str>) -> Result<String, String> {
    let look = validate(LookInput {
        font: Some(font),
        opponent_weight: weight,
        ..LookInput::default()
    })?;
    let svg = one_game(&look)?;
    let line = svg
        .lines()
        .find(|line| line.contains(">North IF<"))
        .unwrap();
    let (_, weight) = line.split_once("font-weight=\"").unwrap();
    Ok(weight.split('"').next().unwrap().to_string())
}

#[test]
fn the_opponents_are_drawn_in_the_chosen_weight_semibold_without_one() {
    let inter = [None, Some("regular"), Some("semibold"), Some("bold")]
        .map(|weight| opponent_weight("Inter", weight).unwrap());
    let bebas = opponent_weight("Bebas Neue", Some("semibold")).unwrap();
    let refused = opponent_weight("Inter", Some("light")).err();

    assert_eq!(
        (inter, bebas.as_str(), refused.as_deref()),
        (
            ["600", "400", "600", "700"].map(str::to_string),
            "700",
            Some("the opponent weight is regular, semibold or bold"),
        )
    );
}

#[test]
fn the_row_spacing_of_the_look_is_that_of_the_picture() {
    // The top of the only chip, which a higher row puts further down
    let chip_top = |spacing| {
        let look = validate(LookInput {
            row_spacing: spacing,
            ..LookInput::default()
        });
        let svg = one_game(&look.unwrap()).unwrap();
        let chip = svg.lines().find(|line| line.starts_with("<rect")).unwrap();
        let (_, y) = chip.split_once(" y=\"").unwrap();
        y.split('"').next().unwrap().parse::<f32>().unwrap()
    };

    assert!(chip_top(Some("150")) > chip_top(None));
}

#[test]
fn a_regular_date_is_drawn_with_the_space_before_it_kept() {
    let look = validate(LookInput {
        date_weight: Some("regular"),
        ..LookInput::default()
    });
    let svg = one_game(&look.unwrap()).unwrap();
    let line = svg.lines().find(|line| line.contains("> 6 Feb<")).unwrap();

    assert!(
        line.contains(r#"xml:space="preserve""#) && line.contains(r#"font-weight="400""#),
        "{line}"
    );
}

#[test]
fn the_date_is_drawn_in_the_chosen_weight_and_another_is_refused() {
    let date = |font, weight| {
        let look = validate(LookInput {
            font: Some(font),
            date_weight: weight,
            ..LookInput::default()
        })?;
        let svg = one_game(&look)?;
        // The heading's last line, whether or not the weekday is in it
        let line = svg.lines().find(|line| line.contains("6 Feb<")).unwrap();
        let (_, weight) = line.split_once("font-weight=\"").unwrap();
        Ok::<_, String>(weight.split('"').next().unwrap().to_string())
    };
    let inter = [None, Some("semibold"), Some("bold")].map(|weight| date("Inter", weight).unwrap());
    let bebas = date("Bebas Neue", Some("semibold")).unwrap();
    let refused = date("Inter", Some("light")).err();

    assert_eq!(
        (inter, bebas.as_str(), refused.as_deref()),
        (
            ["700", "600", "700"].map(str::to_string),
            "700",
            Some("the date weight is regular, semibold or bold"),
        )
    );
}

/// A game of a list.
fn game() -> Row {
    Row {
        id: "1".to_string(),
        starts_at: chrono::DateTime::parse_from_rfc3339("2027-02-06T10:00:00+01:00").unwrap(),
        venue: "Sport Hall".to_string(),
        host: None,
        opponent: Some("North IF".to_string()),
        chips: vec!["P12".to_string()],
        series: None,
    }
}

/// The layout of one day of `count` games, on a square picture of 4000, where
/// the lists of these tests have room to spare.
fn listed(count: usize, input: LookInput) -> Layout {
    laid_out(count, &Fields::default().look(input).unwrap())
}

/// As [`listed`], with the look made.
fn laid_out(count: usize, look: &Look) -> Layout {
    let rows: Vec<Row> = (0..count).map(|_| game()).collect();
    let block = Block {
        heading: Templates::new(Language::Swedish, None, None, None)
            .unwrap()
            .heading_parts(rows[0].starts_at.date_naive(), Language::English),
        rows: &rows,
    };
    let db = fontdb();
    let measure = measure(&db, look.font);
    lay_out(&[block], look, (4000, 4000), &measure).unwrap()
}

/// The row spacing and the heading size of the layout, in percent of the
/// usual ones.
fn percents(layout: &Layout) -> (f32, f32) {
    let baselines: Vec<f32> = layout
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { y, text, .. } if text == "North IF" => Some(*y),
            _ => None,
        })
        .collect();
    let Item::Text { size: heading, .. } = &layout.items[0] else {
        panic!("the heading is first");
    };
    (
        ((baselines[1] - baselines[0]) / (layout.size * 1.65) * 100.0).round(),
        (heading / (layout.size * 1.25) * 100.0).round(),
    )
}

#[test]
fn with_auto_adjust_the_spacing_and_heading_size_follow_the_number_of_rows() {
    let adjusted = [8, 3].map(|count| {
        percents(&listed(
            count,
            LookInput {
                auto_adjust: true,
                ..LookInput::default()
            },
        ))
    });

    assert_eq!(adjusted, [(130.0, 130.0), (170.0, 145.0)]);
}

#[test]
fn with_auto_adjust_the_area_for_many_games_is_used_from_5_rows() {
    // Where the heading starts, which is at the left of the area
    let left = |count, area_many| {
        let layout = listed(
            count,
            LookInput {
                area: Some("10,0,60,100"),
                area_many,
                auto_adjust: true,
                ..LookInput::default()
            },
        );
        let Item::Text { x, .. } = &layout.items[0] else {
            panic!("the heading is first");
        };
        *x
    };
    let many = Some("30,0,60,100");

    assert_eq!(
        [left(4, many), left(5, many), left(5, None)],
        [400.0, 1200.0, 400.0]
    );
}

#[test]
fn with_auto_adjust_the_list_and_its_panel_are_centred_in_the_area() {
    let list = |panel_opacity| {
        listed(
            3,
            LookInput {
                area: Some("10,10,60,80"),
                panel_opacity: Some(panel_opacity),
                auto_adjust: true,
                ..LookInput::default()
            },
        )
    };
    // The area is from 400 down to 3600
    let (top, bottom) = (400.0, 3600.0);
    let bare = list("0");
    let size = bare.size;
    // Lines of 1.9 and 1.65 times the text of a row, at 145 and 170 percent,
    // with the baseline 0.36 of the text's size below the middle
    let Item::Text {
        y, size: heading, ..
    } = &bare.items[0]
    else {
        panic!("the heading is first");
    };
    let first = y - size * 1.9 * 1.45 / 2.0 - heading * 0.36;
    let last = match bare.items.last() {
        Some(Item::Text { y, .. }) => y - size * 0.36 + size * 1.65 * 1.7 / 2.0,
        _ => panic!("the opponent is last"),
    };
    let panel = list("60").panel.unwrap();
    let off = [
        (first - top) - (bottom - last),
        (panel.y - top) - (bottom - panel.y - panel.height),
    ];

    assert!(
        off.iter().all(|off| off.abs() <= 1.0) && first > top + 1.0,
        "{off:?}"
    );
}

#[test]
fn with_auto_adjust_a_row_spacing_or_heading_size_asked_for_wins() {
    let adjusted = |row_spacing, heading_size| {
        percents(&listed(
            8,
            LookInput {
                row_spacing,
                heading_size,
                auto_adjust: true,
                ..LookInput::default()
            },
        ))
    };

    assert_eq!(
        [adjusted(None, Some("120")), adjusted(Some("200"), None)],
        [(130.0, 120.0), (200.0, 130.0)]
    );
}

#[test]
fn with_auto_adjust_and_no_area_asked_for_the_standard_areas_are_used() {
    // Where the heading starts, which is at the left of the area
    let left = |count, area, area_many| {
        let off = Fields {
            auto_adjust: false,
            ..Fields::default()
        };
        let input = LookInput {
            area,
            area_many,
            auto_adjust: true,
            ..LookInput::default()
        };
        let layout = laid_out(count, &off.look(input).unwrap());
        let Item::Text { x, .. } = &layout.items[0] else {
            panic!("the heading is first");
        };
        x.round()
    };
    let few = Some("10,0,60,100");
    let many = Some("30,0,60,100");

    assert_eq!(
        [
            [left(4, None, None), left(5, None, None)],
            [left(4, few, None), left(5, few, None)],
            [left(4, None, many), left(5, None, many)],
        ],
        [[2160.0, 1760.0], [400.0, 400.0], [2160.0, 1200.0]]
    );
}
