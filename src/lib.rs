// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

//! A lightweight, textual tagging system aimed at DJs for managing custom metadata.
//!
//! Refer to [`docs`] for more information about the idea and the specification.

pub mod docs;

use std::{
    borrow::Cow,
    cmp::Reverse,
    fmt,
    str::{FromStr, Utf8Error},
};

use derive_more::{Display, Error};
use percent_encoding::{percent_decode_str, utf8_percent_encode};

pub mod facet;
pub use self::facet::Facet;

pub mod label;
pub use self::label::Label;

pub mod props;
pub use self::props::{InvalidPropertyError, Name, Property, Value};

pub trait StringTyped: Sized + AsRef<str> + fmt::Debug + fmt::Display {
    fn from_str_slice(s: &str) -> Self;

    fn from_cow_str(from_cow: Cow<'_, str>) -> Self;

    fn from_format_args(from_format_args: fmt::Arguments<'_>) -> Self;

    fn as_str(&self) -> &str;
}

impl StringTyped for String {
    fn from_str_slice(s: &str) -> Self {
        s.to_owned()
    }

    fn from_cow_str(from_cow: Cow<'_, str>) -> Self {
        from_cow.into_owned()
    }

    fn from_format_args(from_format_args: fmt::Arguments<'_>) -> Self {
        std::fmt::format(from_format_args)
    }

    fn as_str(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "compact_str")]
pub use compact_str;

#[cfg(feature = "compact_str")]
impl StringTyped for crate::compact_str::CompactString {
    fn from_str_slice(s: &str) -> Self {
        s.into()
    }

    fn from_cow_str(from_cow: Cow<'_, str>) -> Self {
        from_cow.into()
    }

    fn from_format_args(from_format_args: fmt::Arguments<'_>) -> Self {
        crate::compact_str::ToCompactString::to_compact_string(&from_format_args)
    }

    fn as_str(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "smol_str")]
pub use smol_str;

#[cfg(feature = "smol_str")]
impl StringTyped for crate::smol_str::SmolStr {
    fn from_str_slice(s: &str) -> Self {
        s.into()
    }

    fn from_cow_str(from_cow: Cow<'_, str>) -> Self {
        from_cow.into()
    }

    fn from_format_args(from_format_args: fmt::Arguments<'_>) -> Self {
        crate::smol_str::ToSmolStr::to_smolstr(&from_format_args)
    }

    fn as_str(&self) -> &str {
        self.as_str()
    }
}

/// Check if the given label, facet, or property name is valid.
///
/// All components share the same constraints: No leading or trailing
/// whitespace and no leading slash `/`. An empty string is valid.
fn is_valid_component(component: &str) -> bool {
    component.trim() == component && !component.starts_with('/')
}

/// The components of a tag
///
/// The combination of components is not validated. Use [`Tag::from_parts()`]
/// to obtain a valid tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagParts<F, L, N, V> {
    /// The label
    pub label: L,

    /// The facet
    pub facet: F,

    /// The properties
    pub props: Vec<Property<N, V>>,
}

/// Reason why [`TagParts`] do not form a valid [`Tag`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, Error)]
pub enum InvalidTagError {
    /// The label is invalid, see also [`label::is_valid()`].
    #[display("invalid label")]
    Label,

    /// The facet is invalid, see also [`facet::is_valid()`].
    #[display("invalid facet")]
    Facet,

    /// Tags without a label need a facet that either has a date-like suffix
    /// or is accompanied by properties.
    #[display("neither a label nor a facet with properties or a date-like suffix")]
    Incomplete,
}

/// A valid tag
///
/// Tags are immutable. Use [`Tag::into_parts()`] and [`Tag::from_parts()`]
/// for modifying a tag.
///
/// Tags are equal if their components are equal, regardless of how they
/// have been encoded originally.
#[derive(Debug, Clone)]
pub struct Tag<F, L, N, V> {
    parts: TagParts<F, L, N, V>,

    /// The token from which the tag has been decoded by [`DecodedTags::decode_str()`].
    ///
    /// Only present if it differs from the result of [`Tag::encode()`].
    original_token: Option<String>,
}

impl<F, L, N, V> PartialEq for Tag<F, L, N, V>
where
    F: PartialEq,
    L: PartialEq,
    N: PartialEq,
    V: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        let Self {
            parts,
            original_token: _,
        } = self;
        *parts == other.parts
    }
}

impl<F, L, N, V> Eq for Tag<F, L, N, V>
where
    F: Eq,
    L: Eq,
    N: Eq,
    V: Eq,
{
}

impl<F, L, N, V> Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
{
    /// Create a tag from its components.
    ///
    /// Valid tags could be encoded and decoded again without loss.
    ///
    /// # Errors
    ///
    /// Returns an [`InvalidTagError`] if the components do not form a valid tag.
    pub fn from_parts(parts: TagParts<F, L, N, V>) -> Result<Self, InvalidTagError> {
        let TagParts {
            label,
            facet,
            props,
        } = &parts;
        if !label.is_valid() {
            return Err(InvalidTagError::Label);
        }
        if !facet.is_valid() {
            return Err(InvalidTagError::Facet);
        }
        if label.is_empty()
            && (facet.is_empty() || (props.is_empty() && !facet.has_date_like_suffix()))
        {
            return Err(InvalidTagError::Incomplete);
        }
        Ok(Self {
            parts,
            original_token: None,
        })
    }

    /// Dissolve the tag into its components.
    #[must_use]
    pub fn into_parts(self) -> TagParts<F, L, N, V> {
        self.parts
    }

    /// Check for a non-empty label.
    #[must_use]
    pub fn has_label(&self) -> bool {
        !self.label().is_empty()
    }

    /// Return the empty or valid label.
    #[must_use]
    pub const fn label(&self) -> &L {
        &self.parts.label
    }

    /// Check for a non-empty facet.
    #[must_use]
    pub fn has_facet(&self) -> bool {
        !self.facet().is_empty()
    }

    /// Return the empty or valid facet.
    #[must_use]
    pub const fn facet(&self) -> &F {
        &self.parts.facet
    }

    /// Check for non-empty properties.
    #[must_use]
    pub const fn has_props(&self) -> bool {
        !self.props().is_empty()
    }

    /// Return the properties.
    #[must_use]
    pub const fn props(&self) -> &[Property<N, V>] {
        self.parts.props.as_slice()
    }
}

mod encoding {
    use percent_encoding::{AsciiSet, CONTROLS};

    const CONTROLS_ESCAPE: &AsciiSet = &CONTROLS.add(b'%');

    /// <https://url.spec.whatwg.org/#fragment-percent-encode-set>
    const FRAGMENT: &AsciiSet = &CONTROLS_ESCAPE
        .add(b' ')
        .add(b'"')
        .add(b'<')
        .add(b'>')
        .add(b'`');

    pub(super) const LABEL: &AsciiSet = FRAGMENT;

    /// <https://url.spec.whatwg.org/#query-percent-encode-set>
    const QUERY: &AsciiSet = &CONTROLS_ESCAPE
        .add(b' ')
        .add(b'"')
        .add(b'<')
        .add(b'>')
        .add(b'#');

    pub(super) const PROPS: &AsciiSet = &QUERY.add(b'&').add(b'=');

    /// <https://url.spec.whatwg.org/#path-percent-encode-set>
    const PATH: &AsciiSet = &QUERY.add(b'`').add(b'?').add(b'{').add(b'}');

    /// The colon `:` is added to prevent that a facet prefix is
    /// interpreted as the URL scheme, e.g. `genre` in `genre:house`.
    ///
    /// The backslash `\` is added, because URL parsers treat
    /// it like a slash `/` at the start of the path.
    pub(super) const FACET: &AsciiSet = &PATH.add(b':').add(b'\\');
}

impl<F, L, N, V> Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    /// Encode a tag as a string.
    ///
    /// # Errors
    ///
    /// Returns an [`fmt::Error`] if writing into the buffer fails.
    pub fn encode_into<W: fmt::Write>(&self, write: &mut W) -> fmt::Result {
        let TagParts {
            label,
            facet,
            props,
        } = &self.parts;
        let encoded_facet = utf8_percent_encode(facet.as_str(), encoding::FACET);
        write!(write, "{encoded_facet}")?;
        let mut separator = '?';
        for prop in props {
            let encoded_name = utf8_percent_encode(prop.name().as_str(), encoding::PROPS);
            let encoded_value = utf8_percent_encode(prop.value().as_str(), encoding::PROPS);
            write!(write, "{separator}{encoded_name}={encoded_value}")?;
            separator = '&';
        }
        if !label.is_empty() {
            let encoded_label = utf8_percent_encode(label.as_str(), encoding::LABEL);
            write!(write, "#{encoded_label}")?;
        }
        Ok(())
    }

    /// Encode a tag as a string.
    #[must_use]
    pub fn encode(&self) -> String {
        self.to_string()
    }
}

impl<F, L, N, V> fmt::Display for Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.encode_into(f)
    }
}

/// A decoding error
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, Error)]
pub enum DecodeError {
    /// The encoded input is empty.
    #[display("empty encoded input")]
    Empty,

    /// The encoded input has leading or trailing whitespace.
    #[display("leading/trailing whitespace in encoded input")]
    LeadingOrTrailingWhitespace,

    /// The encoded input contains an unencoded control character.
    #[display("control character in encoded input")]
    ControlCharacter,

    /// The encoded input starts with a backslash.
    #[display("encoded input starts with a backslash `\\`")]
    LeadingBackslash,

    /// The encoded input starts with a URI scheme.
    #[display("encoded input starts with a scheme")]
    Scheme,

    /// A percent-decoded component is not valid UTF-8.
    Utf8(Utf8Error),

    /// A property contains more than one unencoded `=` separator.
    #[display("malformed name=value property")]
    MalformedProperty,

    /// A decoded property is invalid.
    InvalidProperty(InvalidPropertyError),

    /// The decoded components do not form a valid tag.
    InvalidTag(InvalidTagError),
}

/// Check if the encoded input starts with a URI scheme.
///
/// <https://www.rfc-editor.org/rfc/rfc3986#section-3.1>
fn starts_with_scheme(encoded: &str) -> bool {
    encoded.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Percent-decode a single component.
fn decode_component<T: StringTyped>(encoded: &str) -> Result<T, DecodeError> {
    percent_decode_str(encoded)
        .decode_utf8()
        .map(T::from_cow_str)
        .map_err(DecodeError::Utf8)
}

/// Decode a single, encoded `name=value` property.
///
/// Empty properties, e.g. caused by consecutive `&` separators,
/// and properties with an empty name like `=value` are rejected.
fn decode_prop<N: Name, V: Value>(encoded: &str) -> Result<Property<N, V>, DecodeError> {
    let (name_encoded, value_encoded) = encoded.split_once('=').unwrap_or((encoded, ""));
    if value_encoded.contains('=') {
        return Err(DecodeError::MalformedProperty);
    }
    let name = decode_component(name_encoded)?;
    let value = decode_component(value_encoded)?;
    Property::new(name, value).map_err(DecodeError::InvalidProperty)
}

impl<F, L, N, V> Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    /// Decode a tag from an encoded token.
    ///
    /// The `encoded` input must not contain any leading/trailing whitespace.
    /// The caller is responsible to ensure that no leading/trailing whitespace
    /// is present if decoding should not fail because of this. Separating
    /// whitespace between tokens should already be discarded when tokenizing
    /// the input text.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] if the encoded input cannot be decoded as a valid tag.
    pub fn decode_str(encoded: &str) -> Result<Self, DecodeError> {
        if encoded.trim() != encoded {
            return Err(DecodeError::LeadingOrTrailingWhitespace);
        }
        if encoded.is_empty() {
            return Err(DecodeError::Empty);
        }
        // All control characters are percent-encoded when encoding a tag.
        if encoded.contains(|c: char| c.is_ascii_control()) {
            return Err(DecodeError::ControlCharacter);
        }
        // URL parsers treat a leading backslash like a leading slash. A leading
        // slash is rejected when validating the decoded facet.
        if encoded.starts_with('\\') {
            return Err(DecodeError::LeadingBackslash);
        }
        // The first `#` starts the fragment, which might contain any
        // of the other separators.
        let (path_and_query, fragment) = encoded.split_once('#').unwrap_or((encoded, ""));
        let (path, query) = path_and_query
            .split_once('?')
            .unwrap_or((path_and_query, ""));
        if starts_with_scheme(path) {
            return Err(DecodeError::Scheme);
        }
        let props = if query.is_empty() {
            vec![]
        } else {
            query
                .split('&')
                .map(decode_prop)
                .collect::<Result<_, _>>()?
        };
        Self::from_parts(TagParts {
            label: decode_component(fragment)?,
            facet: decode_component(path)?,
            props,
        })
        .map_err(DecodeError::InvalidTag)
    }
}

impl<F, L, N, V> FromStr for Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    type Err = DecodeError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        // This implementation permits leading/trailing whitespace,
        // other than `Tag::decode_str()` which is more strict.
        Tag::decode_str(input.trim())
    }
}

/// Tags decoded from a text field
///
/// Other than for a single [`Tag`] the original tokens are considered when
/// comparing for equality. Equal instances are re-encoded as the same text.
#[derive(Debug, Clone)]
pub struct DecodedTags<F, L, N, V> {
    /// The decoded tags
    pub tags: Vec<Tag<F, L, N, V>>,

    /// The remaining, undecoded prefix.
    pub undecoded_prefix: String,
}

impl<F, L, N, V> PartialEq for DecodedTags<F, L, N, V>
where
    F: PartialEq,
    L: PartialEq,
    N: PartialEq,
    V: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        let Self {
            tags,
            undecoded_prefix,
        } = self;
        *undecoded_prefix == other.undecoded_prefix
            && *tags == other.tags
            && tags
                .iter()
                .map(|tag| &tag.original_token)
                .eq(other.tags.iter().map(|tag| &tag.original_token))
    }
}

impl<F, L, N, V> Eq for DecodedTags<F, L, N, V>
where
    F: Eq,
    L: Eq,
    N: Eq,
    V: Eq,
{
}

const JOIN_ENCODED_TOKENS_CHAR: char = ' ';

impl<F, L, N, V> DecodedTags<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    /// Create a new instance from tags and an undecoded prefix.
    #[must_use]
    pub const fn new(tags: Vec<Tag<F, L, N, V>>, undecoded_prefix: String) -> Self {
        Self {
            tags,
            undecoded_prefix,
        }
    }

    /// Decode from a string slice.
    ///
    /// The original tokens of the decoded tags are preserved for re-encoding,
    /// even if they differ from the result of [`Tag::encode()`].
    #[must_use]
    pub fn decode_str(encoded: &str) -> Self {
        let mut undecoded_prefix = encoded;
        let mut tags = vec![];
        // Reuse a single buffer for encoding all tags.
        let mut reencoded = String::new();
        loop {
            // Skip trailing whitespace, but stop at the first newline character.
            let remainder =
                undecoded_prefix.trim_end_matches(|c: char| c != '\n' && c.is_whitespace());
            if remainder.is_empty() {
                // Discard any preceding whitespace if all tokens have been decoded as tags.
                // Newlines and text without any tags are preserved.
                if !tags.is_empty() {
                    undecoded_prefix = "";
                }
                break;
            }
            if remainder.ends_with('\n') {
                break;
            }
            // Split after the last whitespace character, if any.
            let (next_remainder, next_token) = remainder.split_at(
                remainder
                    .trim_end_matches(|c: char| !c.is_whitespace())
                    .len(),
            );
            debug_assert_ne!(next_token, "");
            debug_assert_eq!(next_token.trim(), next_token);
            let Ok(mut tag) = Tag::decode_str(next_token) else {
                break;
            };
            reencoded.clear();
            if tag.encode_into(&mut reencoded).is_err() || reencoded != next_token {
                tag.original_token = Some(next_token.to_owned());
            }
            tags.push(tag);
            undecoded_prefix = next_remainder;
        }
        tags.reverse();
        Self {
            tags,
            undecoded_prefix: undecoded_prefix.to_owned(),
        }
    }

    /// Encode the contents into a separate buffer.
    ///
    /// Adds a space character before the first encoded tag, if the
    /// `undecoded_prefix` is not empty and does not end with a
    /// whitespace character.
    ///
    /// Tags obtained from [`Self::decode_str()`] are written with their original
    /// token. All other tags are encoded with [`Tag::encode_into()`], including
    /// those that have been recreated with [`Tag::from_parts()`].
    ///
    /// # Errors
    ///
    /// Returns an [`fmt::Error`] if writing into the buffer fails.
    pub fn encode_into<W: fmt::Write>(&self, write: &mut W) -> fmt::Result {
        let Self {
            tags,
            undecoded_prefix,
        } = self;
        write.write_str(undecoded_prefix)?;
        let mut append_separator =
            !undecoded_prefix.is_empty() && !undecoded_prefix.ends_with(char::is_whitespace);
        for tag in tags {
            if append_separator {
                write.write_char(JOIN_ENCODED_TOKENS_CHAR)?;
            }
            if let Some(original_token) = &tag.original_token {
                write.write_str(original_token)?;
            } else {
                tag.encode_into(write)?;
            }
            append_separator = true;
        }
        Ok(())
    }

    /// Re-encode the contents.
    ///
    /// Same as [`Self::encode_into()`], but returns the result as a string.
    #[must_use]
    pub fn reencode(&self) -> String {
        self.to_string()
    }

    /// Reorder and deduplicate tags.
    ///
    /// The first of multiple equal tags is retained, including its original token.
    ///
    /// Canonical ordering:
    ///   1. Tags without a facet
    ///   2. Tags with a non-date-like facet
    ///   3. Tags with a date-like facet (by descending suffix)
    ///
    /// Within each group tags are sorted by facet, then by label. For tags with
    /// equal facets those with a label are sorted before those without a label.
    /// Tags with equal facets and labels are sorted by their properties.
    ///
    /// Tags with a date-like facet are sorted in descending order by their
    /// date-like suffix, i.e. newer dates are sorted before older dates.
    pub fn reorder_and_dedup(&mut self) {
        fn props_key<N: Name, V: Value>(
            props: &[Property<N, V>],
        ) -> impl Iterator<Item = (&str, &str)> {
            props
                .iter()
                .map(|prop| (prop.name().as_str(), prop.value().as_str()))
        }
        self.tags.sort_by(|lhs, rhs| {
            let TagParts {
                label: lhs_label,
                facet: lhs_facet,
                props: lhs_props,
            } = &lhs.parts;
            let TagParts {
                label: rhs_label,
                facet: rhs_facet,
                props: rhs_props,
            } = &rhs.parts;
            let lhs_date_like_suffix = facet::date_like_suffix(lhs_facet.as_str());
            let rhs_date_like_suffix = facet::date_like_suffix(rhs_facet.as_str());
            // Tags with a date-like facet after all other tags (`None` < `Some`),
            // in descending order by decimal digits encoded as ASCII chars
            lhs_date_like_suffix
                .map(Reverse)
                .cmp(&rhs_date_like_suffix.map(Reverse))
                // Tags without a facet before tags with a facet
                .then_with(|| rhs_facet.is_empty().cmp(&lhs_facet.is_empty()))
                .then_with(|| lhs_facet.cmp(rhs_facet))
                // Tags with a label before tags without a label
                .then_with(|| lhs_label.is_empty().cmp(&rhs_label.is_empty()))
                .then_with(|| lhs_label.cmp(rhs_label))
                // Tags with equal facets and labels by their properties
                // to ensure that all duplicates become adjacent
                .then_with(|| props_key(lhs_props).cmp(props_key(rhs_props)))
        });
        self.tags.dedup();
    }
}

impl<F, L, N, V> fmt::Display for DecodedTags<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.encode_into(f)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod proptests;
