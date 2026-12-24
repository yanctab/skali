//! What `--auto-adjust` chooses from the number of rows of the weekend.

use super::look::{Area, Look};

/// What a list of a number of rows is set with.
struct Pick {
    /// The number of rows this is for.
    pub bucket: usize,
    /// In percent, as in the look.
    pub row_spacing: u16,
    pub heading_size: u16,
}

/// Picked by rendering every bucket on a real background and comparing by eye.
const PICKS: [Pick; 6] = [
    pick(2, 190, 150),
    pick(4, 170, 145),
    pick(6, 140, 130),
    pick(8, 130, 130),
    pick(10, 95, 110),
    pick(12, 90, 105),
];

/// The least bucket that has the area for many games.
const MANY: usize = 6;

const fn pick(bucket: usize, row_spacing: u16, heading_size: u16) -> Pick {
    Pick {
        bucket,
        row_spacing,
        heading_size,
    }
}

/// The number of rows the look is picked for: `rows` rounded up.
pub fn bucket(rows: usize) -> usize {
    for_rows(rows).bucket
}

/// What a list of `rows` rows is set with; above the last bucket, as that.
fn for_rows(rows: usize) -> &'static Pick {
    let last = &PICKS[PICKS.len() - 1];
    PICKS
        .iter()
        .find(|pick| pick.bucket >= rows)
        .unwrap_or(last)
}

/// The row spacing and heading size of a list of `rows` rows.
pub fn sizes(look: &Look, rows: usize) -> (u16, u16) {
    if !look.auto_adjust {
        return (look.row_spacing, look.heading_size);
    }
    let pick = for_rows(rows);
    let or_given = |given, asked, picked| if given { asked } else { picked };
    (
        or_given(look.given.row_spacing, look.row_spacing, pick.row_spacing),
        or_given(
            look.given.heading_size,
            look.heading_size,
            pick.heading_size,
        ),
    )
}

/// The area the list of `rows` rows goes in.
pub fn area(look: &Look, rows: usize) -> Area {
    match look.area_many {
        Some(many) if look.auto_adjust && bucket(rows) >= MANY => many,
        _ => look.area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bucket_is_the_number_of_rows_rounded_up_and_at_most_12() {
        assert_eq!([1, 2, 5, 12, 13].map(bucket), [2, 2, 6, 12, 12]);
    }
}
