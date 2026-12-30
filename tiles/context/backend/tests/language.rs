//! The tiles' texts on the panel, in each language skali knows.

#[test]
fn every_tile_has_a_swedish_title_and_description() {
    let missing: Vec<String> = tile_context::module()
        .tiles
        .into_iter()
        .filter(|tile| !tile.titles.contains_key("sv") || !tile.descriptions.contains_key("sv"))
        .map(|tile| tile.id)
        .collect();
    assert_eq!(missing, Vec::<String>::new());
}
