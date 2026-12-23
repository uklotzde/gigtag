// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

use jiff::civil::Date;

use crate::{Facet as _, StringTyped};

#[test]
fn try_split_into_prefix_and_date_like_suffix_should_accept_and_preserve_invalid_whitespace() {
    let date = Date::constant(2022, 6, 25);
    let facet = String::from_str_slice("@20220625");
    assert_eq!(
        ("", Some(date)),
        facet.try_split_into_prefix_and_parse_date_suffix().unwrap()
    );
    let facet = String::from_str_slice("a \tb c\n @20220625");
    assert_eq!(
        ("a \tb c\n ", Some(date)),
        facet.try_split_into_prefix_and_parse_date_suffix().unwrap()
    );
}

#[test]
fn try_split_into_prefix_and_date_like_suffix_should_accept_invalid_dates() {
    let facet = String::from_str_slice("@00000000");
    assert_eq!(
        ("", "@00000000"),
        facet.try_split_into_prefix_and_date_like_suffix().unwrap()
    );
    assert_eq!(
        ("", None),
        facet.try_split_into_prefix_and_parse_date_suffix().unwrap()
    );
    let facet = String::from_str_slice("abc@99999999");
    assert_eq!(
        ("abc", "@99999999"),
        facet.try_split_into_prefix_and_date_like_suffix().unwrap()
    );
    assert_eq!(
        ("abc", None),
        facet.try_split_into_prefix_and_parse_date_suffix().unwrap()
    );
    let facet = String::from_str_slice("abc @19700230");
    assert_eq!(
        ("abc ", "@19700230"),
        facet.try_split_into_prefix_and_date_like_suffix().unwrap()
    );
    assert_eq!(
        ("abc ", None),
        facet.try_split_into_prefix_and_parse_date_suffix().unwrap()
    );
}

#[test]
fn try_split_into_prefix_and_date_like_suffix_should_reject_non_date_like_suffixes() {
    for facet in [
        // The suffix would start in the middle of the 2-byte char 'ä'.
        "ä12345678",
        // Non-ASCII digits would put the split inside a multi-byte char.
        "@٠٠٠٠٠٠٠٠",
        "abcdefghi",
        "a-20220625",
        "@2022062x",
    ] {
        assert_eq!(
            None,
            super::try_split_into_prefix_and_date_like_suffix(facet),
            "{facet}"
        );
        assert_eq!(
            None,
            super::try_split_into_prefix_and_parse_date_suffix(facet),
            "{facet}"
        );
    }
    assert_eq!(
        Some(("ä", "@20220625")),
        super::try_split_into_prefix_and_date_like_suffix("ä@20220625")
    );
}

#[test]
fn has_date_like_suffix() {
    assert!(super::has_date_like_suffix("@20220625"));
    assert!(super::has_date_like_suffix("a@20220625"));
    assert!(!super::has_date_like_suffix("a @20220625"));
    assert!(!super::has_date_like_suffix("a-20220625"));
    assert!(!super::has_date_like_suffix("a20220625"));
    assert!(!super::has_date_like_suffix("a\u{a0}@20220625"));
}

#[test]
fn has_date_like_suffix_should_reject_non_ascii_digits() {
    // Arabic-Indic digits
    assert!(!super::has_date_like_suffix("@٠٠٠٠٠٠٠٠"));
    assert!(!super::has_date_like_suffix("a@٢٠٢٢٠٦٢٥"));
    assert!(!super::has_invalid_date_like_suffix("a @٢٠٢٢٠٦٢٥"));
}

#[test]
fn has_invalid_date_like_suffix() {
    assert!(super::has_invalid_date_like_suffix("a @20220625"));
    assert!(super::has_invalid_date_like_suffix("a\t@20220625"));
    assert!(super::has_invalid_date_like_suffix("a\u{a0}@20220625"));
    assert!(!super::has_invalid_date_like_suffix("@20220625"));
    assert!(!super::has_invalid_date_like_suffix("a@20220625"));
    assert!(!super::has_invalid_date_like_suffix("a 20220625"));
}

#[test]
fn facets_with_dot_segments_are_invalid() {
    for facet in [
        ".", "..", "./a", "../a", "a/.", "a/..", "a/./b", "a/../b", "a//./b",
    ] {
        assert!(!super::is_valid(facet), "{facet}");
    }
    for facet in [
        ".a", "a.", "...", "a/.b", "a/b..", "a/.../b", "%2E", "a/%2E%2E",
    ] {
        assert!(super::is_valid(facet), "{facet}");
    }
}

#[test]
fn facets_with_whitespace_before_date_like_suffix_are_invalid() {
    for facet in ["a @20220625", "a\t@20220625", "a\u{a0}@00000000"] {
        assert!(!super::is_valid(facet), "{facet}");
        assert!(!facet.to_owned().is_valid(), "{facet}");
    }
    for facet in ["@20220625", "a@20220625", "a b@20220625", "a 20220625"] {
        assert!(super::is_valid(facet), "{facet}");
    }
}

#[test]
fn from_prefix_with_date_suffix() {
    for (date, expected) in [
        (Date::constant(2022, 6, 25), "a@20220625"),
        (Date::constant(0, 1, 1), "a@00000101"),
        (Date::constant(9999, 12, 31), "a@99991231"),
    ] {
        let facet = String::from_prefix_with_date_suffix("a", date).unwrap();
        assert_eq!(expected, facet);
        assert_eq!(
            Some(("a", Some(date))),
            facet.try_split_into_prefix_and_parse_date_suffix()
        );
    }
}

#[test]
fn from_prefix_with_date_suffix_should_reject_negative_years() {
    for date in [
        Date::constant(-1, 12, 31),
        Date::constant(-5, 1, 2),
        Date::MIN,
    ] {
        assert!(
            String::from_prefix_with_date_suffix("a", date).is_err(),
            "{date}"
        );
    }
}
