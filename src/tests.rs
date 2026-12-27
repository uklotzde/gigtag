// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

use crate::{DecodeError, Facet as _, InvalidPropertyError, InvalidTagError};

type Tag = super::Tag<String, String, String, String>;
type TagParts = super::TagParts<String, String, String, String>;
type Property = super::Property<String, String>;
type DecodedTags = super::DecodedTags<String, String, String, String>;

fn prop(name: &str, value: &str) -> Property {
    Property::new(name.to_owned(), value.to_owned()).unwrap()
}

fn try_tag(label: &str, facet: &str, props: Vec<Property>) -> Result<Tag, InvalidTagError> {
    Tag::from_parts(TagParts {
        label: label.to_owned(),
        facet: facet.to_owned(),
        props,
    })
}

#[test]
fn empty_tag_is_invalid() {
    assert_eq!(
        Err(InvalidTagError::Incomplete),
        Tag::from_parts(TagParts::default())
    );
}

#[test]
fn tag_with_only_a_label_is_valid() {
    let parts = TagParts {
        label: "A label".to_owned(),
        ..Default::default()
    };
    let tag = Tag::from_parts(parts.clone()).unwrap();
    assert_eq!("A label", tag.label());
    assert_eq!(parts, tag.into_parts());
}

#[test]
fn tag_with_only_a_date_like_facet_is_valid() {
    assert!(try_tag("", "@01234567", vec![]).is_ok());
}

#[test]
fn tag_with_only_a_non_date_like_facet_is_invalid() {
    assert_eq!(
        Err(InvalidTagError::Incomplete),
        try_tag("", "non-date-like-facet", vec![])
    );
}

#[test]
fn tag_with_only_properties_is_invalid() {
    assert_eq!(
        Err(InvalidTagError::Incomplete),
        try_tag("", "", vec![prop("name", "value")])
    );
}

#[test]
fn tag_with_only_a_non_date_like_facet_and_props_is_valid() {
    assert!(try_tag("", "non-date-like-facet", vec![prop("name", "value")]).is_ok());
}

/// Encode and decode all valid combinations of the given components.
///
/// Each component is accompanied by its expected encoding.
#[track_caller]
fn assert_encode_decode(
    (label, encoded_label): (&String, &str),
    (facet, encoded_facet): (&String, &str),
    (props, encoded_props): (&Vec<Property>, &str),
) {
    for (parts, encoded) in [
        (
            TagParts {
                label: label.clone(),
                ..Default::default()
            },
            format!("#{encoded_label}"),
        ),
        (
            TagParts {
                label: label.clone(),
                facet: facet.clone(),
                ..Default::default()
            },
            format!("{encoded_facet}#{encoded_label}"),
        ),
        (
            TagParts {
                label: label.clone(),
                props: props.clone(),
                ..Default::default()
            },
            format!("?{encoded_props}#{encoded_label}"),
        ),
        (
            TagParts {
                facet: facet.clone(),
                props: props.clone(),
                ..Default::default()
            },
            format!("{encoded_facet}?{encoded_props}"),
        ),
        (
            TagParts {
                label: label.clone(),
                facet: facet.clone(),
                props: props.clone(),
            },
            format!("{encoded_facet}?{encoded_props}#{encoded_label}"),
        ),
    ] {
        let tag = Tag::from_parts(parts).unwrap();
        assert_eq!(encoded, tag.encode());
        assert_eq!(tag, Tag::decode_str(&encoded).unwrap());
    }
}

#[test]
fn encode_decode() {
    let label = "My Tag (foo+bar)".to_owned();
    let encoded_label = "My%20Tag%20(foo+bar)";
    let facet = "a/date//facet+with ?special#characters and whitespace@20220625".to_owned();
    let encoded_facet = "a/date//facet+with%20%3Fspecial%23characters%20and%20whitespace@20220625";
    let props = vec![
        prop("prop?\n \t1", "Hello, World!"),
        prop("prop #2", "0.123"),
    ];
    let encoded_props = "prop?%0A%20%091=Hello,%20World!&prop%20%232=0.123";
    assert_encode_decode(
        (&label, encoded_label),
        (&facet, encoded_facet),
        (&props, encoded_props),
    );
}

#[test]
fn encode_decode_reserved_and_special_characters() {
    let label = "!#$&'()*+,/:;=?@[]%Label~!#$&'()*+,/:;=?@[]".to_owned();
    let encoded_label = "!#$&'()*+,/:;=?@[]%25Label~!#$&'()*+,/:;=?@[]";
    let facet = "!#$&'()*+,/:;=?@[]%Facet~!#$&'()*+,/:;=?@[]".to_owned();
    let encoded_facet = "!%23$&'()*+,/%3A;=%3F@[]%25Facet~!%23$&'()*+,/%3A;=%3F@[]";
    let props = vec![prop(
        "!#$&'()*+,/:;=?@[]%Name~!#$&'()*+,/:;=?@[]",
        "!#$&'()*+,/:;=?@[]%Value~!#$&'()*+,/:;=?@[]",
    )];
    let encoded_props = "!%23$%26'()*+,/:;%3D?@[]%25Name~!%23$%26'()*+,/:;%3D?@[]=!%23$%26'()*+,/:\
                         ;%3D?@[]%25Value~!%23$%26'()*+,/:;%3D?@[]";
    assert_encode_decode(
        (&label, encoded_label),
        (&facet, encoded_facet),
        (&props, encoded_props),
    );
}

#[test]
fn should_fail_to_decode_empty_input() {
    assert!(Tag::decode_str("").is_err());
    assert!(Tag::decode_str(" ").is_err());
    assert!(Tag::decode_str("\t").is_err());
    assert!(Tag::decode_str("\n").is_err());
    assert!(Tag::decode_str(" \t \n ").is_err());
}

#[test]
fn should_fail_to_decode_leading_input_with_leading_or_trailing_whitespace() {
    let encoded = "#label";
    assert!(Tag::decode_str(encoded).is_ok());
    assert!(Tag::decode_str(&format!(" {encoded}")).is_err());
    assert!(Tag::decode_str(&format!("{encoded} ")).is_err());
}

#[test]
fn should_fail_to_decode_label_with_leading_or_trailing_whitespace() {
    assert!(Tag::decode_str("#label").is_ok());
    assert!(Tag::decode_str("#%20label").is_err());
    assert!(Tag::decode_str("#label%20").is_err());
}

#[test]
fn should_fail_to_decode_facet_with_leading_or_trailing_whitespace() {
    assert!(Tag::decode_str("facet#label").is_ok());
    assert!(Tag::decode_str("%20facet#label").is_err());
    assert!(Tag::decode_str("facet%20#label").is_err());
}

#[test]
fn should_fail_to_decode_facet_with_leading_slash() {
    assert!(Tag::decode_str("fa/cet?name=val").is_ok());
    assert!(Tag::decode_str("/fa/cet?name=val").is_err());
    assert!(Tag::decode_str("//fa/cet?name=val").is_err());
    assert!(Tag::decode_str("fa/cet#label").is_ok());
    assert!(Tag::decode_str("/fa/cet#label").is_err());
    assert!(Tag::decode_str("//fa/cet#label").is_err());
    assert!(Tag::decode_str("@12345678").is_ok());
    assert!(Tag::decode_str("/@12345678").is_err());
    assert!(Tag::decode_str("//@12345678").is_err());
}

#[test]
fn should_fail_to_decode_invalid_input() {
    assert!(Tag::decode_str("reserved#character").is_ok());
    assert!(Tag::decode_str("reserved:#character").is_err());
    assert!(Tag::decode_str("@01234567").is_ok());
    assert!(Tag::decode_str("01234567").is_err());
    assert!(Tag::decode_str("@01234567?").is_ok());
    assert!(Tag::decode_str("01234567?").is_err());
    assert!(Tag::decode_str("@01234567#").is_ok());
    assert!(Tag::decode_str("01234567#").is_err());
    assert!(Tag::decode_str("@01234567?#").is_ok());
    assert!(Tag::decode_str("01234567?#").is_err());
}

#[test]
fn should_fail_to_decode_prop_name_with_leading_or_trailing_whitespace() {
    assert!(Tag::decode_str("facet?name=val").is_ok());
    assert!(Tag::decode_str("facet?%20name=val").is_err());
    assert!(Tag::decode_str("facet?name%20=val").is_err());
}

#[test]
fn parse_from_str_allows_leading_or_trailing_whitespace() {
    assert_eq!("label", " #label".parse::<Tag>().unwrap().label().as_str());
    assert_eq!("label", "#label ".parse::<Tag>().unwrap().label().as_str());
    assert_eq!(
        "@20220625",
        " @20220625".parse::<Tag>().unwrap().facet().as_str()
    );
    assert_eq!(
        "@20220625",
        "@20220625 ".parse::<Tag>().unwrap().facet().as_str()
    );
}

#[test]
fn tags_with_date_facets() {
    for (facet, is_date_like) in [
        ("@20220625", true),
        ("text@20220625", true),
        ("20220625", false),
    ] {
        let parts = TagParts {
            facet: facet.into(),
            ..Default::default()
        };
        assert_eq!(is_date_like, parts.facet.has_date_like_suffix(), "{facet}");
        assert_eq!(is_date_like, Tag::from_parts(parts).is_ok(), "{facet}");
    }
}

#[test]
fn reencode() {
    fn reencode(encoded: &str) {
        let decoded = Tag::decode_str(encoded).unwrap();
        assert_eq!(encoded, decoded.encode());
    }
    reencode("#My%20Label");
    reencode("?name=val#My%20Label");
    reencode("@20220625");
    reencode("@20220625#My%20Label");
    reencode("@20220625?name=val1&name=val2");
    reencode("@20220625?name=val#My%20Label");
    reencode("a%20facet@20220625");
    reencode("a%20facet@20220625#My%20Label");
    reencode("a%20facet@20220625?name=val");
    reencode("a%20facet@20220625?name=val#My%20Label");
    reencode("facet#label");
    reencode("facet@20220625");
    reencode("facet?name=value");
    reencode("facet?a=1&b=#label");
    reencode("a%20b@20220625?n%3Dx=v%26w#l%20m");
}

#[test]
fn should_fail_to_decode_date_like_facet_with_whitespace_before_suffix() {
    assert!(Tag::decode_str("@20220625").is_ok());
    assert!(Tag::decode_str("%09@20220625").is_err()); // leading tab '\t' in facet
    assert!(Tag::decode_str("@20220625%09").is_err()); // trailing tab '\t' in facet
    assert!(Tag::decode_str("a%20facet@20220625").is_ok());
    assert!(Tag::decode_str("a%20facet%20@20220625").is_err()); // space ' '
    assert!(Tag::decode_str("a%20facet%2020220625#label").is_ok()); // space ' ', but not date-like
    assert!(Tag::decode_str("a%20facet%09@20220625").is_err()); // tab '\t'
    assert!(Tag::decode_str("a%20facet%0920220625#label").is_ok()); // tab '\t', but not date-like
    assert!(Tag::decode_str("a%20facet%0A@20220625").is_err()); // newline '\n'
    assert!(Tag::decode_str("a%20facet%0A20220625#label").is_ok()); // newline '\n', but not date-like
}

#[test]
fn decoding_should_skip_empty_components() {
    assert!(Tag::decode_str("@20220625").is_ok());
    assert!(Tag::decode_str("@20220625?").is_ok());
    assert!(Tag::decode_str("@20220625#").is_ok());
    assert!(Tag::decode_str("@20220625?#").is_ok());
    assert!(Tag::decode_str("?#label").is_ok());
}

#[test]
fn decode_and_reencode_single_tag_without_leading_or_trailing_whitespace() {
    let decoded_tags = DecodedTags::decode_str("#Tag1");
    assert_eq!(decoded_tags.undecoded_prefix, "");
    let reencoded = decoded_tags.reencode();
    assert_eq!("#Tag1", reencoded);
}

#[test]
fn decode_and_reencode_tags_exhaustive() {
    let decoded = DecodedTags::decode_str("  #Tag1\t#Tag%202  wishlist@20220526#Someone \t");
    assert_eq!(decoded.undecoded_prefix, "");
    let reencoded = decoded.reencode();
    assert_eq!("#Tag1 #Tag%202 wishlist@20220526#Someone", reencoded);
}

#[test]
fn decode_and_reencode_tags_partially() {
    let undecoded_prefix = "This text should be preserved including the trailing newline\n";
    let encoded = format!("{undecoded_prefix}#Tag1\t#Tag%202  wishlist@20220526#Someone \t");
    let decoded = DecodedTags::decode_str(&encoded);
    assert_eq!(undecoded_prefix, decoded.undecoded_prefix);
    assert_eq!(3, decoded.tags.len());
    let reencoded = decoded.reencode();
    assert_eq!(
        format!("{undecoded_prefix}#Tag1 #Tag%202 wishlist@20220526#Someone"),
        reencoded
    );
}

#[test]
fn reencode_should_preserve_original_tokens() {
    for text in [
        "Is it good really?yes",
        "Live Café#1",
        "100%#1",
        "comment played@20220625?# a/b:c#label #%c3%a4",
        // Equal tags with different tokens
        "#%C3%A4 #ä #%c3%a4 #ä",
    ] {
        let decoded = DecodedTags::decode_str(text);
        assert!(!decoded.tags.is_empty(), "{text}");
        let mut encoded = String::new();
        decoded.encode_into(&mut encoded).unwrap();
        assert_eq!(text, encoded);
        assert_eq!(text, decoded.reencode());
    }
}

#[test]
fn reencode_should_preserve_text_without_tags() {
    for text in [
        "",
        " ",
        "\t \u{a0}",
        "\n",
        "  \n",
        "\n  ",
        "no tags ",
        "#A\n",
    ] {
        let decoded = DecodedTags::decode_str(text);
        assert!(decoded.tags.is_empty(), "{text:?}");
        assert_eq!(text, decoded.undecoded_prefix);
        assert_eq!(text, decoded.reencode());
    }
}

#[test]
fn reencode_should_preserve_leading_newlines() {
    for (text, undecoded_prefix) in [
        ("\n#A", "\n"),
        ("\n\n#A #B", "\n\n"),
        ("\r\n#A", "\r\n"),
        (" \n\t#A", " \n\t"),
    ] {
        let decoded = DecodedTags::decode_str(text);
        assert!(!decoded.tags.is_empty(), "{text:?}");
        assert_eq!(undecoded_prefix, decoded.undecoded_prefix);
        assert_eq!(text, decoded.reencode());
    }
}

#[test]
fn decode_should_discard_leading_whitespace_without_newline() {
    let decoded = DecodedTags::decode_str(" \t\u{a0}#A");
    assert_eq!("", decoded.undecoded_prefix);
    assert_eq!("#A", decoded.reencode());
}

#[test]
fn reencode_modified_tags_with_original_tokens() {
    let mut decoded = DecodedTags::decode_str("text: #ö #ü #ä #ä");
    assert_eq!(4, decoded.tags.len());
    let mut parts = decoded.tags[1].clone().into_parts();
    parts.label = "é".into();
    decoded.tags[1] = Tag::from_parts(parts).unwrap();
    decoded.tags.push("#new%20tag".parse().unwrap());
    decoded.reorder_and_dedup();
    // Only the modified tag is encoded anew
    assert_eq!("text: #new%20tag #ä #%C3%A9 #ö", decoded.reencode());
}

#[test]
fn original_tokens_should_stick_to_their_tags() {
    // Equal tags with different tokens
    let mut decoded = DecodedTags::decode_str("#%C3%A4 #ä #%c3%a4");
    assert_eq!(decoded.tags[0], decoded.tags[1]);
    assert_eq!(decoded.tags[1], decoded.tags[2]);
    decoded.tags.swap(0, 2);
    assert_eq!("#%c3%a4 #ä #%C3%A4", decoded.reencode());
    decoded.tags.remove(0);
    assert_eq!("#ä #%C3%A4", decoded.reencode());
    // Tags could be moved into another instance
    let moved = DecodedTags::new(decoded.tags.clone(), "text".to_owned());
    assert_eq!("text #ä #%C3%A4", moved.reencode());
    // The first of multiple equal tags is retained
    decoded.reorder_and_dedup();
    assert_eq!("#ä", decoded.reencode());
    // Tag::encode() and recreated tags do not use the original token
    let tag = decoded.tags.remove(0);
    assert_eq!("#%C3%A4", tag.encode());
    decoded
        .tags
        .push(Tag::from_parts(tag.into_parts()).unwrap());
    assert_eq!("#%C3%A4", decoded.reencode());
}

#[test]
fn decoded_tags_with_different_original_tokens_are_not_equal() {
    let unencoded = DecodedTags::decode_str("#ä");
    let encoded = DecodedTags::decode_str("#%C3%A4");
    assert_eq!(unencoded.tags, encoded.tags);
    assert_ne!(unencoded.reencode(), encoded.reencode());
    assert_ne!(unencoded, encoded);

    assert_eq!(unencoded, DecodedTags::decode_str(" #ä "));
    // The original token is only relevant if it differs from the encoded tag.
    let recreated = Tag::from_parts(encoded.tags[0].clone().into_parts()).unwrap();
    assert_eq!(encoded, DecodedTags::new(vec![recreated], String::new()));
}

#[test]
fn encode_should_report_write_errors() {
    struct FailingWriter;
    impl std::fmt::Write for FailingWriter {
        fn write_str(&mut self, _: &str) -> std::fmt::Result {
            Err(std::fmt::Error)
        }
    }
    for text in ["#A", "text #A"] {
        let decoded = DecodedTags::decode_str(text);
        assert_eq!(
            Err(std::fmt::Error),
            decoded.encode_into(&mut FailingWriter)
        );
    }
}

#[test]
fn reorder_and_dedup1() {
    let mut decoded = DecodedTags::decode_str(
        " Arbitrary comments with\twhitespace  before the first\n valid gig tag\t #b \
         @20220624#label \
            wishlist@20220625 #C @20220624#Label #A  wishlist@20220625 \
         wishlist@20220625#By%20someone\t\r \
            @20220626#Label non-data-like-facet#a non-data-like-facet#B @20220626#Label",
    );
    assert_eq!(12, decoded.tags.len());
    decoded.reorder_and_dedup();
    assert_eq!(10, decoded.tags.len());
    assert_eq!(
        " Arbitrary comments with\twhitespace  before the first\n valid gig tag\t #A #C #b \
         non-data-like-facet#B non-data-like-facet#a @20220626#Label \
         wishlist@20220625#By%20someone wishlist@20220625 @20220624#Label @20220624#label",
        decoded.reencode()
    );
}

#[test]
fn reorder_and_dedup2() {
    let mut decoded = DecodedTags::decode_str(
        " Arbitrary comments with\twhitespace  before the first\n valid gig tag #NoTagBeforeWhitespace \n@20220624#Label \
            wishlist@20220625#By%20someone wishlist@20220625 #first_gigtag @20220624#Label\t\
            wishlist@20220625\t @20220626#Label #first_gigtag @20220626#Label",
    );
    assert_eq!(9, decoded.tags.len());
    decoded.reorder_and_dedup();
    assert_eq!(5, decoded.tags.len());
    assert_eq!(
        " Arbitrary comments with\twhitespace  before the first\n valid gig tag #NoTagBeforeWhitespace \n#first_gigtag \
         @20220626#Label wishlist@20220625#By%20someone wishlist@20220625 @20220624#Label",
        decoded.reencode()
    );
}

#[test]
fn facet_with_non_ascii_digits_is_not_date_like() {
    // Arabic-Indic digits, percent-encoded
    let encoded = "@%D9%A0%D9%A0%D9%A0%D9%A0%D9%A0%D9%A0%D9%A0%D9%A0";
    assert!(encoded.parse::<Tag>().is_err());
    let mut decoded = DecodedTags::decode_str("@٠٠٠٠٠٠٠٠#label @20220625");
    assert_eq!(2, decoded.tags.len());
    assert!(!decoded.tags[0].facet().has_date_like_suffix());
    // Must not panic
    decoded.reorder_and_dedup();
    assert_eq!("@٠٠٠٠٠٠٠٠", decoded.tags[0].facet());
}

#[test]
fn decode_tags_separated_by_multi_byte_whitespace() {
    // U+00A0 (no-break space, 2 bytes) and U+3000 (ideographic space, 3 bytes)
    let decoded = DecodedTags::decode_str("prefix\u{a0}#a\u{3000}#b");
    assert_eq!(2, decoded.tags.len());
    assert_eq!("a", decoded.tags[0].label());
    assert_eq!("b", decoded.tags[1].label());
    assert_eq!("prefix\u{a0}", decoded.undecoded_prefix);

    // Only multi-byte whitespace before the first tag is discarded
    let decoded = DecodedTags::decode_str("\u{3000}#a");
    assert_eq!(1, decoded.tags.len());
    assert_eq!("", decoded.undecoded_prefix);

    // Undecodable token after multi-byte whitespace
    let decoded = DecodedTags::decode_str("#a\u{a0}/b");
    assert_eq!(0, decoded.tags.len());
    assert_eq!("#a\u{a0}/b", decoded.undecoded_prefix);
}

#[test]
fn decode_should_reject_properties_with_an_empty_name() {
    for encoded in [
        "facet?=value#label",
        "facet?=#label",
        "facet?a=1&&b=2#label",
        "facet?&a=1#label",
        "facet?a=1&#label",
        "facet?&",
        "@20220625?=value",
    ] {
        assert!(encoded.parse::<Tag>().is_err(), "{encoded}");
    }
    // Empty values are still permitted
    let tag = "facet?a=&b#label".parse::<Tag>().unwrap();
    assert_eq!(2, tag.props().len());
}

#[test]
fn decoded_tags_should_stop_at_property_with_an_empty_name() {
    let decoded = DecodedTags::decode_str("#a facet?=value#b");
    assert_eq!(0, decoded.tags.len());
    assert_eq!("#a facet?=value#b", decoded.undecoded_prefix);
}

#[test]
fn tag_with_invalid_components_is_invalid() {
    let props = vec![prop("name", "value")];
    assert!(try_tag("label", "facet", props.clone()).is_ok());
    for label in [" label", "/label"] {
        assert_eq!(
            Err(InvalidTagError::Label),
            try_tag(label, "facet", props.clone())
        );
    }
    for facet in ["a/../b", "facet ", "/facet", "facet @20220625"] {
        assert_eq!(
            Err(InvalidTagError::Facet),
            try_tag("label", facet, props.clone())
        );
    }
}

#[test]
fn property_with_empty_or_invalid_name_is_invalid() {
    for (name, err) in [
        ("", InvalidPropertyError::EmptyName),
        ("name ", InvalidPropertyError::InvalidName),
        ("/name", InvalidPropertyError::InvalidName),
    ] {
        assert_eq!(Err(err), Property::new(name.to_owned(), String::new()));
    }
    assert_eq!(
        ("name".to_owned(), "value".to_owned()),
        prop("name", "value").into_parts()
    );
}

#[test]
fn decode_should_report_the_cause() {
    for (encoded, err) in [
        ("", DecodeError::Empty),
        (" #label", DecodeError::LeadingOrTrailingWhitespace),
        ("a\nb#label", DecodeError::ControlCharacter),
        ("\\a#label", DecodeError::LeadingBackslash),
        ("genre:house#label", DecodeError::Scheme),
        ("facet?a=b=c", DecodeError::MalformedProperty),
        (
            "facet?=value",
            DecodeError::InvalidProperty(InvalidPropertyError::EmptyName),
        ),
        (
            "facet?%20a=b",
            DecodeError::InvalidProperty(InvalidPropertyError::InvalidName),
        ),
        ("#%20label", DecodeError::InvalidTag(InvalidTagError::Label)),
        (
            "/facet#label",
            DecodeError::InvalidTag(InvalidTagError::Facet),
        ),
        (
            "facet",
            DecodeError::InvalidTag(InvalidTagError::Incomplete),
        ),
    ] {
        assert_eq!(Err(err), Tag::decode_str(encoded), "{encoded:?}");
    }
    for encoded in ["#%FF", "%FF#label", "facet?%FF=value", "facet?name=%FF"] {
        assert!(
            matches!(Tag::decode_str(encoded), Err(DecodeError::Utf8(_))),
            "{encoded}"
        );
    }
}

#[test]
fn reorder_and_dedup_non_adjacent_tags_with_properties() {
    let mut decoded =
        DecodedTags::decode_str("f?p=1#a f?p=2#a f?p=1#a f#a f?p=2#a f?p=1&q=0#a f#a");
    assert_eq!(7, decoded.tags.len());
    decoded.reorder_and_dedup();
    assert_eq!("f#a f?p=1#a f?p=1&q=0#a f?p=2#a", decoded.reencode());
}

#[test]
fn decode_should_reject_input_with_an_empty_authority() {
    // URL parsers treat backslashes like slashes and strip
    // leading control characters, resulting in an empty path.
    for encoded in ["\\/", "\\\\", "\\\\#label", "\0//", "\0//#label"] {
        assert!(Tag::decode_str(encoded).is_err(), "{encoded:?}");
    }
    let decoded = DecodedTags::decode_str("#label \\/");
    assert_eq!(0, decoded.tags.len());
    assert_eq!("#label \\/", decoded.undecoded_prefix);
}

#[test]
fn encode_and_decode_facet_with_colon() {
    let tag = try_tag("label", "genre:house", vec![]).unwrap();
    let encoded = tag.encode();
    assert_eq!("genre%3Ahouse#label", encoded);
    assert_eq!(tag, encoded.parse().unwrap());
    // A raw colon is interpreted as a URI scheme separator
    assert!("genre:house#label".parse::<Tag>().is_err());
}

#[test]
fn decode_facet_with_unencoded_colon_after_slash() {
    // Previously encoded tags with a colon after the first slash
    // in the facet are still decoded.
    let tag = "a/b:c#label".parse::<Tag>().unwrap();
    assert_eq!("a/b:c", tag.facet());
    assert_eq!("a/b%3Ac#label", tag.encode());
}

#[test]
fn encode_and_decode_facet_with_backslashes() {
    for facet in ["\\", "\\a", "a\\", "\\\\", "a\\b", "a/\\", "\\b@20220625"] {
        let tag = try_tag("label", facet, vec![]).unwrap();
        let encoded = tag.encode();
        assert!(!encoded.contains('\\'), "{encoded}");
        assert_eq!(tag, encoded.parse().unwrap(), "{encoded}");
    }
}

#[test]
fn decode_should_reject_input_with_a_leading_backslash() {
    // URL parsers treat a leading backslash like a leading slash
    for encoded in ["\\", "\\a", "\\#label", "\\a#label", "\\?a=b#label"] {
        assert!(Tag::decode_str(encoded).is_err(), "{encoded:?}");
    }
    // Previously encoded tags with a backslash that is not leading are still decoded
    assert_eq!("a\\b", "a\\b#label".parse::<Tag>().unwrap().facet());
}

#[test]
fn decode_should_reject_input_with_control_characters() {
    for encoded in [
        "a\nb#label",
        "a\tb#label",
        "a\rb#label",
        "#a\tb",
        "facet?a=b\nc#label",
        "\0#label",
        "#label\0",
        "\u{1}a#label",
        "a\u{1}#label",
        "a\u{7f}#label",
    ] {
        assert!(Tag::decode_str(encoded).is_err(), "{encoded:?}");
    }
    // Control characters are always percent-encoded
    let tag = try_tag("a\nb\0", "c\td\u{7f}", vec![prop("e\u{1}", "f\rg")]).unwrap();
    let encoded = tag.encode();
    assert!(
        !encoded.contains(|c: char| c.is_ascii_control()),
        "{encoded:?}"
    );
    assert_eq!(tag, encoded.parse().unwrap());
}

#[test]
fn decode_should_reject_dot_segments_in_facet() {
    for encoded in [
        ".#label",
        "..#label",
        "./a#label",
        "a/../b#label",
        "a/./b?n=v",
        "%2E#label",
        "%2e%2E#label",
        ".%2E/a#label",
        "a/%2E%2e#label",
        "../a@20220625",
    ] {
        assert!(Tag::decode_str(encoded).is_err(), "{encoded:?}");
    }
    // Dots in the label or properties are not affected
    let tag = "a.b/c..?..=.#..".parse::<Tag>().unwrap();
    assert_eq!("a.b/c..", tag.facet());
    assert_eq!("..", tag.label());
    assert_eq!("..", tag.props()[0].name());
    assert_eq!(".", tag.props()[0].value());
    // Encoded percent characters are not decoded twice
    let tag = "%252E#label".parse::<Tag>().unwrap();
    assert_eq!("%2E", tag.facet());
    assert_eq!("%252E#label", tag.encode());
}

#[test]
fn decode_should_reject_input_with_a_scheme() {
    for encoded in [
        "https://#label",
        "https://host/facet#label",
        "genre:house#label",
        "a+b-c.1:facet#label",
        // Used to be decoded as the facet "foo"
        "dummy:/foo#label",
        "dummy:///foo#label",
        "DUMMY:/foo@20220625",
    ] {
        assert!(Tag::decode_str(encoded).is_err(), "{encoded:?}");
    }
    // The text before the colon is not a valid scheme
    let tag = "1:2#label".parse::<Tag>().unwrap();
    assert_eq!("1:2", tag.facet());
    // Colons in the label or properties are not affected
    let tag = "a?b:c=d:e#f:g".parse::<Tag>().unwrap();
    assert_eq!("a", tag.facet());
    assert_eq!("b:c", tag.props()[0].name());
    assert_eq!("d:e", tag.props()[0].value());
    assert_eq!("f:g", tag.label());
}
