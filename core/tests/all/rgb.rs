//! Not in the C# tests: the words of the error for a colour that is not `#RRGGBB`.
use sobreiro_core::colours::Rgb;

#[test]
fn a_bad_colour_error_names_the_text_given() {
    let error = Rgb::parse("zzz").unwrap_err();

    assert_eq!(error.to_string(), "Expected #RRGGBB, got 'zzz'.");
}
