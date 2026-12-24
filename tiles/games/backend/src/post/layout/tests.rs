use chrono::DateTime;

use super::*;

const AREA: Rect = Rect {
    x: 500.0,
    y: 100.0,
    width: 400.0,
    height: 600.0,
};

/// Every character is half as wide as the text is high.
fn measure(text: &str, _bold: bool, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.5
}

fn rows(count: usize) -> Vec<Row> {
    let row = || Row {
        id: "1".to_string(),
        starts_at: DateTime::parse_from_rfc3339("2027-02-06T10:00:00+01:00").unwrap(),
        venue: "Sport Hall".to_string(),
        opponent: Some("North IF".to_string()),
        chips: vec!["P12".to_string()],
        series: None,
    };
    (0..count).map(|_| row()).collect()
}

/// The size of the list of `count` rows, and whether all of it is inside the
/// area; or why it is refused.
fn laid_out(count: usize) -> Result<(f32, bool), &'static str> {
    let rows = rows(count);
    let block = Block {
        heading: "Saturday 6 Feb".to_string(),
        rows: &rows,
    };
    let layout = layout(&[block], AREA, (10.0, 40.0), &measure)?;
    let inside = layout.items.iter().all(|item| {
        let (left, right, bottom) = match item {
            Item::Text {
                x,
                y,
                size,
                bold,
                text,
            } => (*x, x + measure(text, *bold, *size), *y),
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
        (true, true, true, Err(TOO_MANY))
    );
}
