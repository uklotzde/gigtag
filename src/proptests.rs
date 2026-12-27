// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

//! Property-based tests

use proptest::prelude::*;

use crate::{Facet as _, facet};

type Tag = super::Tag<String, String, String, String>;
type TagParts = super::TagParts<String, String, String, String>;
type Property = super::Property<String, String>;
type DecodedTags = super::DecodedTags<String, String, String, String>;

/// Characters with a special meaning for encoding, decoding, or tokenizing.
const SPECIAL_CHARS: &[char] = &[
    ' ', '\t', '\n', '\r', '\u{a0}', '\u{3000}', '/', '\\', '.', ':', '#', '?', '&', '=', '%', '@',
    '+', '0', '9', 'ä', '٠', '😀',
];

fn any_char() -> impl Strategy<Value = char> {
    prop_oneof![
        any::<char>(),
        prop::sample::select(SPECIAL_CHARS),
        prop::char::range('a', 'z'),
    ]
}

fn any_string(max_len: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(any_char(), 0..=max_len).prop_map(String::from_iter)
}

/// Strip leading/trailing whitespace and leading slashes.
fn into_valid_component(s: &str) -> String {
    s.trim_start_matches(|c: char| c == '/' || c.is_whitespace())
        .trim_end()
        .to_owned()
}

fn valid_component(max_len: usize) -> impl Strategy<Value = String> {
    any_string(max_len).prop_map(|s| into_valid_component(&s))
}

fn date_like_suffix() -> impl Strategy<Value = String> {
    "[0-9]{8}".prop_map(|digits| format!("@{digits}"))
}

fn valid_facet() -> impl Strategy<Value = String> {
    (valid_component(12), prop::option::of(date_like_suffix())).prop_filter_map(
        "invalid facet",
        |(prefix, suffix)| {
            let facet = prefix + suffix.as_deref().unwrap_or_default();
            facet::is_valid(&facet).then_some(facet)
        },
    )
}

fn valid_prop() -> impl Strategy<Value = Property> {
    (valid_component(8), any_string(8)).prop_filter_map("invalid property", |(name, value)| {
        Property::new(name, value).ok()
    })
}

fn valid_tag() -> impl Strategy<Value = Tag> {
    (
        valid_component(12),
        valid_facet(),
        prop::collection::vec(valid_prop(), 0..=3),
    )
        .prop_filter_map("invalid tag", |(label, facet, props)| {
            Tag::from_parts(TagParts {
                label,
                facet,
                props,
            })
            .ok()
        })
}

fn whitespace_separator() -> impl Strategy<Value = &'static str> {
    prop::sample::select(&[" ", "  ", "\t", "\u{a0}", "\u{3000}", " \t "][..])
}

proptest! {
    #[test]
    fn encoded_tag_is_a_single_token(tag in valid_tag()) {
        let encoded = tag.encode();
        prop_assert!(!encoded.is_empty());
        prop_assert!(!encoded.contains(char::is_whitespace), "{encoded:?}");
    }

    #[test]
    fn decode_encoded_tag(tag in valid_tag()) {
        let encoded = tag.encode();
        let decoded = Tag::decode_str(&encoded);
        prop_assert!(decoded.is_ok(), "{encoded:?}: {decoded:?}");
        prop_assert_eq!(tag, decoded.unwrap(), "{:?}", encoded);
    }

    #[test]
    fn decode_encoded_tags(
        tags in prop::collection::vec((valid_tag(), whitespace_separator()), 0..=4),
    ) {
        let mut encoded = String::new();
        for (tag, separator) in &tags {
            encoded.push_str(separator);
            tag.encode_into(&mut encoded).unwrap();
        }
        let decoded = DecodedTags::decode_str(&encoded);
        prop_assert_eq!("", decoded.undecoded_prefix.as_str(), "{:?}", encoded);
        let tags = tags.into_iter().map(|(tag, _)| tag).collect::<Vec<_>>();
        prop_assert_eq!(&tags, &decoded.tags, "{:?}", encoded);
    }

    #[test]
    fn decode_arbitrary_tag_without_panic(input in any_string(24)) {
        // Must not panic
        if let Ok(tag) = Tag::decode_str(&input) {
            // Unencoded control characters must be rejected
            prop_assert!(!input.contains(|c: char| c.is_ascii_control()), "{input:?}");
            let redecoded = Tag::decode_str(&tag.encode()).ok();
            prop_assert_eq!(Some(tag), redecoded, "{:?}", input);
        }
        drop(input.parse::<Tag>());
    }

    #[test]
    fn decode_arbitrary_text_without_panic(input in any_string(48)) {
        // Must not panic
        let mut decoded = DecodedTags::decode_str(&input);
        let reencoded = decoded.reencode();
        // Only whitespace might change
        prop_assert!(
            input.split_whitespace().eq(reencoded.split_whitespace()),
            "{input:?} -> {reencoded:?}"
        );
        // Newlines must be preserved
        prop_assert_eq!(
            input.rfind('\n').map(|index| &input[..=index]),
            reencoded.rfind('\n').map(|index| &reencoded[..=index])
        );
        if decoded.tags.is_empty() {
            prop_assert_eq!(&input, &reencoded);
        }
        let mut redecoded = DecodedTags::decode_str(&reencoded);
        prop_assert_eq!(&decoded, &redecoded, "{:?} -> {:?}", input, reencoded);
        decoded.reorder_and_dedup();
        redecoded.reorder_and_dedup();
        prop_assert_eq!(&decoded, &redecoded);
        for tag in &decoded.tags {
            // Must not panic
            let _ = tag.facet().try_split_into_prefix_and_parse_date_suffix();
        }
    }

    #[test]
    fn reorder_and_dedup_is_idempotent_and_removes_all_duplicates(
        tags in prop::collection::vec(valid_tag(), 0..=6),
        duplicates in prop::collection::vec(any::<prop::sample::Index>(), 0..=6),
    ) {
        let mut all_tags = tags.clone();
        if !tags.is_empty() {
            all_tags.extend(duplicates.iter().map(|index| index.get(&tags).clone()));
        }
        let mut decoded = DecodedTags::new(all_tags, String::new());
        decoded.reorder_and_dedup();
        for (i, tag) in decoded.tags.iter().enumerate() {
            prop_assert!(!decoded.tags[i + 1..].contains(tag), "duplicate {tag:?}");
        }
        for tag in &tags {
            prop_assert!(decoded.tags.contains(tag));
        }
        let reordered = decoded.clone();
        decoded.reorder_and_dedup();
        prop_assert_eq!(reordered, decoded);
    }
}
