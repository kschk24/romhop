use romhop_core::romm_client::year_of;

#[test]
fn finds_the_year() {
    assert_eq!(year_of("1994-06-01"), Some(1994));
    assert_eq!(year_of("Jun 1, 1994"), Some(1994));
    assert_eq!(year_of("1994"), Some(1994));
    assert_eq!(year_of("n/a"), None);
    assert_eq!(year_of("123456"), None);
}
