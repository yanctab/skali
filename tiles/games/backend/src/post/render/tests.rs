use super::*;
use crate::post::look::Font;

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
        .flat_map(|font| [400, 700].map(|weight| (font.family().to_string(), weight)))
        .collect();
    bundled.sort();

    assert_eq!(faces, bundled);
}
