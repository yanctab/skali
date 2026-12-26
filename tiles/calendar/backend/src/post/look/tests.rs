use super::*;

#[test]
fn the_look_picks_chip_colours_and_refuses_what_is_not_valid() {
    let look = validate(LookInput {
        colour1: Some("#FFFF00"),
        colour2: Some("#101060"),
        team_prefixes: Some(" f , d,, "),
        ..LookInput::default()
    })
    .unwrap();
    let no_prefixes = validate(LookInput {
        team_prefixes: Some(""),
        ..LookInput::default()
    })
    .unwrap();
    let titillium = validate(LookInput {
        font: Some("titillium web"),
        ..LookInput::default()
    })
    .map(|look| look.font.family());
    let refused = |input: LookInput| validate(input).err().map(|error| error.message);

    assert_eq!(
        (
            ["F11", "dam", "P12"].map(|team| chip_colour(&look, team)),
            chip_colour(&no_prefixes, "F11") == no_prefixes.colour2,
            [chip_text("#ffff00"), chip_text("#101060")],
            [
                refused(LookInput {
                    colour1: Some("red"),
                    ..LookInput::default()
                }),
                refused(LookInput {
                    area: Some("50,0,60,100"),
                    ..LookInput::default()
                }),
                refused(LookInput {
                    font: Some("Arial"),
                    ..LookInput::default()
                }),
            ],
            titillium,
        ),
        (
            ["#ffff00", "#ffff00", "#101060"],
            true,
            ["#1d130d", "#ffffff"],
            [
                Some("colour 1 is not a colour: write it like #f4a582".to_string()),
                Some(
                    "the area is left,top,width,height in percent, inside the picture: \
                     like 50,15,45,75"
                        .to_string()
                ),
                Some(
                    "no such font: Inter, Montserrat, Oswald, Roboto Condensed, Bebas Neue \
                     or Titillium Web"
                        .to_string()
                ),
            ],
            Ok("Titillium Web"),
        )
    );
}
