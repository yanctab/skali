//! The picture: an SVG with the background and the list, drawn to PNG.

use resvg::usvg::fontdb;

#[cfg(test)]
mod tests;

/// Regular and bold of each font of the look.
const FONTS: [&[u8]; 10] = [
    include_bytes!("../../fonts/Inter-Regular.ttf"),
    include_bytes!("../../fonts/Inter-Bold.ttf"),
    include_bytes!("../../fonts/Montserrat-Regular.ttf"),
    include_bytes!("../../fonts/Montserrat-Bold.ttf"),
    include_bytes!("../../fonts/Oswald-Regular.ttf"),
    include_bytes!("../../fonts/Oswald-Bold.ttf"),
    include_bytes!("../../fonts/RobotoCondensed-Regular.ttf"),
    include_bytes!("../../fonts/RobotoCondensed-Bold.ttf"),
    include_bytes!("../../fonts/BebasNeue-Regular.ttf"),
    include_bytes!("../../fonts/BebasNeue-Bold.ttf"),
];

/// The fonts the tile can draw with: those bundled with it, and no other.
pub fn fontdb() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    for font in FONTS {
        db.load_font_data(font.to_vec());
    }
    db
}
