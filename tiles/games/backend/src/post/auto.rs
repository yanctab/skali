//! What `--auto-adjust` chooses from the number of rows of the weekend.

/// The numbers of rows a look is picked for.
const BUCKETS: [usize; 6] = [2, 4, 6, 8, 10, 12];

/// The number of rows the look is picked for: `rows` rounded up.
pub fn bucket(rows: usize) -> usize {
    BUCKETS
        .into_iter()
        .find(|bucket| *bucket >= rows)
        .unwrap_or(BUCKETS[BUCKETS.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bucket_is_the_number_of_rows_rounded_up_and_at_most_12() {
        assert_eq!([1, 2, 5, 12, 13].map(bucket), [2, 2, 6, 12, 12]);
    }
}
