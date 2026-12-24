use super::*;
use crate::post::look::{validate, Font, LookInput};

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

/// The SVG of a list with one text, on a picture of 1000 by 500.
fn drawn(input: LookInput) -> String {
    let layout = Layout {
        size: 20.0,
        items: vec![Item::Text {
            x: 520.0,
            y: 80.0,
            size: 20.0,
            bold: false,
            text: "North IF".to_string(),
        }],
    };
    svg(&layout, &validate(input).unwrap(), "bg", (1000, 500))
}

#[test]
fn a_panel_fills_the_list_area_under_the_text_unless_its_opacity_is_0() {
    let panel = |opacity| {
        drawn(LookInput {
            area: Some("50,10,40,80"),
            panel_colour: Some("#102030"),
            panel_opacity: Some(opacity),
            ..LookInput::default()
        })
    };
    let rect = r##"<rect x="500" y="50" width="400" height="400" rx="10" fill="#102030" fill-opacity="0.6"/>"##;
    let shown = panel("60");
    let (before_text, _) = shown.split_once("<text").unwrap();

    assert_eq!(
        (before_text.contains(rect), panel("0").contains("<rect")),
        (true, false),
        "{shown}"
    );
}
