// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

//! A lightweight, textual tagging system aimed at DJs for managing custom metadata.
//!
//! Refer to [`docs`] for more information about the idea and the specification.

pub mod docs;

use std::{borrow::Cow, cmp::Reverse, fmt, str::FromStr, sync::LazyLock};

use anyhow::bail;
use derive_more::{Display, Error};
use percent_encoding::{percent_decode_str, utf8_percent_encode};
use url::Url;

pub mod facet;
pub use self::facet::Facet;

pub mod label;
pub use self::label::Label;

pub mod props;
pub use self::props::{Name, Property, Value};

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// A tag
pub struct Tag<F, L, N, V> {
    /// The label
    pub label: L,

    /// The facet
    pub facet: F,

    /// The properties
    pub props: Vec<Property<N, V>>,
}

impl<F, L, N, V> Tag<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
{
    /// Check for a non-empty label.
    #[must_use]
    pub fn has_label(&self) -> bool {
        debug_assert!(self.label.is_valid());
        !self.label.is_empty()
    }

    /// Return the empty or valid label.
    #[must_use]
    pub fn label(&self) -> &L {
        debug_assert!(self.label.is_valid());
        &self.label
    }

    /// Check for a non-empty facet.
    #[must_use]
    pub fn has_facet(&self) -> bool {
        debug_assert!(self.facet.is_valid());
        !self.facet.is_empty()
    }

    /// Return the empty or valid facet.
    #[must_use]
    pub fn facet(&self) -> &F {
        debug_assert!(self.facet.is_valid());
        &self.facet
    }

    /// Check for non-empty properties.
    #[must_use]
    pub fn has_props(&self) -> bool {
        !self.props().is_empty()
    }

    /// Return the properties.
    #[must_use]
    pub fn props(&self) -> &[Property<N, V>] {
        debug_assert!(self.props.iter().all(Property::is_valid));
        &self.props
    }

    /// Check if the tag is valid.
    ///
    /// Valid tags could be encoded and decoded again without loss.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // The components must be checked before invoking any of the
        // accessors, which only debug-assert their validity.
        self.label.is_valid()
            && self.facet.is_valid()
            && !facet::has_invalid_date_like_suffix(self.facet.as_ref())
            && self.props.iter().all(Property::is_valid)
            && (self.has_label()
                || (self.has_facet() && (self.has_props() || self.facet().has_date_like_suffix())))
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
    /// The backslash `\` is added, because the URL parser treats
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
    /// The tag must be valid.
    ///
    /// # Errors
    ///
    /// Returns an [`fmt::Error`] if writing into the buffer fails.
    pub fn encode_into<W: fmt::Write>(&self, write: &mut W) -> fmt::Result {
        debug_assert!(self.is_valid());
        let encoded_facet = utf8_percent_encode(self.facet().as_str(), encoding::FACET);
        write!(write, "{encoded_facet}")?;
        let mut separator = '?';
        for Property { name, value } in self.props() {
            let encoded_name = utf8_percent_encode(name.as_str(), encoding::PROPS);
            let encoded_value = utf8_percent_encode(value.as_str(), encoding::PROPS);
            write!(write, "{separator}{encoded_name}={encoded_value}")?;
            separator = '&';
        }
        if self.has_label() {
            let encoded_label = utf8_percent_encode(self.label().as_str(), encoding::LABEL);
            write!(write, "#{encoded_label}")?;
        }
        Ok(())
    }

    /// Encode a tag as a string.
    ///
    /// The tag must be valid.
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
#[derive(Debug, Display, Error)]
pub enum DecodeError {
    /// Invalid tag.
    #[display("invalid")]
    InvalidTag,

    /// Parse error.
    Parse(anyhow::Error),
}

// Workaround to prevent RelativeUrlWithoutBase errors
// when parsing relative URLs. The leading slash has to
// be skipped in the resulting path.
static DUMMY_BASE_URL_WITH_ABSOLUTE_PATH: LazyLock<Url> =
    LazyLock::new(|| "dummy:///".parse().unwrap());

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
        let tag = Self::parse_str(encoded).map_err(DecodeError::Parse)?;
        if !tag.is_valid() {
            return Err(DecodeError::InvalidTag);
        }
        Ok(tag)
    }

    /// Parse and validate the individual components.
    ///
    /// The resulting tag as a whole might still be invalid.
    fn parse_str(encoded: &str) -> anyhow::Result<Self> {
        if encoded.trim() != encoded {
            bail!("leading/trailing whitespace in encoded input");
        }
        if encoded.is_empty() {
            bail!("empty encoded input");
        }
        // The URL parser silently removes ASCII tab and newline characters
        // and leading/trailing control characters. All control characters
        // are percent-encoded when encoding a tag.
        if encoded.contains(|c: char| c.is_ascii_control()) {
            bail!("control character in encoded input");
        }
        // The URL parser treats a leading backslash like a leading slash.
        if encoded.starts_with(['/', '\\']) {
            bail!("encoded input starts with leading slash `/` or backslash `\\`");
        }
        // The URL parser removes dot segments from the path, which
        // must be detected before parsing the input.
        let facet_encoded = encoded.split(['?', '#']).next().unwrap_or_default();
        if facet::has_encoded_dot_segment(facet_encoded) {
            bail!("dot segment `.` or `..` in encoded facet '{facet_encoded}'");
        }
        let base_url = &*DUMMY_BASE_URL_WITH_ABSOLUTE_PATH;
        let parse_options = Url::options().base_url(Some(base_url));
        let url = parse_options.parse(encoded)?;
        if url.scheme() != base_url.scheme() || url.has_host() || !url.username().is_empty() {
            bail!("invalid encoded input");
        }
        let fragment = url.fragment().unwrap_or_default();
        debug_assert_eq!(fragment.trim(), fragment);
        let label = percent_decode_str(fragment).decode_utf8()?;
        if !label::is_valid(&label) {
            bail!("invalid label '{label}'");
        }
        // The leading slash in the path from the dummy base URL needs to be skipped.
        // The path is empty if the URL parser recognized an empty authority,
        // e.g. for inputs like `\\/` or `\0//`.
        let path = url.path();
        debug_assert_eq!(path.trim(), path);
        let Some(facet_encoded) = path.strip_prefix('/') else {
            bail!("invalid encoded input");
        };
        let facet = percent_decode_str(facet_encoded).decode_utf8()?;
        if !facet::is_valid(&facet) {
            bail!("invalid facet '{facet}'");
        }
        if facet::has_invalid_date_like_suffix(&facet) {
            bail!("facet with invalid date-like suffix '{facet}'");
        }
        let mut props = vec![];
        let query = url.query().unwrap_or_default();
        debug_assert_eq!(query.trim(), query);
        if !query.is_empty() {
            for name_value_encoded in query.split('&') {
                let (name_encoded, value_encoded) = name_value_encoded
                    .split_once('=')
                    .unwrap_or((name_value_encoded, ""));
                // Empty properties, e.g. caused by consecutive `&` separators,
                // and properties with an empty name like `=value` are rejected.
                if name_encoded.is_empty() {
                    bail!("missing property name");
                }
                if value_encoded.contains('=') {
                    bail!(
                        "malformed name=value property '{name_value}'",
                        name_value = percent_decode_str(name_value_encoded).decode_utf8_lossy()
                    );
                }
                let name = percent_decode_str(name_encoded).decode_utf8()?;
                if !props::is_name_valid(&name) {
                    bail!("invalid property name '{name}'");
                }
                let value = percent_decode_str(value_encoded).decode_utf8()?;
                let prop = Property {
                    name: N::from_cow_str(name),
                    value: V::from_cow_str(value),
                };
                props.push(prop);
            }
        }
        Ok(Self {
            label: L::from_cow_str(label),
            facet: F::from_cow_str(facet),
            props,
        })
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTags<F, L, N, V> {
    /// Valid, decoded tags
    pub tags: Vec<Tag<F, L, N, V>>,

    /// The remaining, undecoded prefix.
    pub undecoded_prefix: String,
}

const JOIN_ENCODED_TOKENS_CHAR: char = ' ';

impl<F, L, N, V> DecodedTags<F, L, N, V>
where
    F: Facet,
    L: Label,
    N: Name,
    V: Value,
{
    /// Decode from a string slice.
    #[must_use]
    pub fn decode_str(encoded: &str) -> Self {
        let mut undecoded_prefix = encoded;
        let mut tags = vec![];
        loop {
            // Skip trailing whitespace, but stop at the first newline character.
            let remainder =
                undecoded_prefix.trim_end_matches(|c: char| c != '\n' && c.is_whitespace());
            if remainder.is_empty() || remainder.ends_with('\n') {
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
            let Ok(tag) = Tag::decode_str(next_token) else {
                break;
            };
            tags.push(tag);
            undecoded_prefix = next_remainder;
        }
        tags.reverse();
        if undecoded_prefix.trim().is_empty() {
            // Discard any preceding whitespace if all tokens have been decoded as tags
            undecoded_prefix = "";
        }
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
    /// # Errors
    ///
    /// Returns an [`fmt::Error`] if writing into the buffer fails.
    pub fn encode_into<W: fmt::Write>(&self, write: &mut W) -> fmt::Result {
        write.write_str(&self.undecoded_prefix)?;
        let append_separator = Self::needs_separator_after_prefix(&self.undecoded_prefix);
        Self::encode_tags_into(append_separator, &self.tags, write)
    }

    /// Re-encode the contents.
    ///
    /// Same as [`Self::encode_into()`], but reuses the buffer of
    /// the `undecoded_prefix` for the result.
    #[must_use]
    pub fn reencode(self) -> String {
        let mut reencoded = self.undecoded_prefix;
        let append_separator = Self::needs_separator_after_prefix(&reencoded);
        let result = Self::encode_tags_into(append_separator, &self.tags, &mut reencoded);
        // Writing into a `String` never fails.
        debug_assert!(result.is_ok());
        reencoded
    }

    /// Check if a separator is needed between the undecoded prefix and the first tag.
    ///
    /// This is the case if the undecoded prefix is not empty and does not end
    /// with a whitespace.
    fn needs_separator_after_prefix(undecoded_prefix: &str) -> bool {
        !undecoded_prefix.is_empty() && !undecoded_prefix.ends_with(char::is_whitespace)
    }

    /// Encode tags separated by whitespace.
    ///
    /// If `append_separator` is `true` a separator is written before the first tag.
    fn encode_tags_into<W: fmt::Write>(
        mut append_separator: bool,
        tags: &[Tag<F, L, N, V>],
        write: &mut W,
    ) -> fmt::Result {
        for tag in tags {
            if append_separator {
                write.write_char(JOIN_ENCODED_TOKENS_CHAR)?;
            }
            tag.encode_into(write)?;
            append_separator = true;
        }
        Ok(())
    }

    /// Reorder and deduplicate tags.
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
            let lhs_date_like_suffix = facet::date_like_suffix(lhs.facet().as_str());
            let rhs_date_like_suffix = facet::date_like_suffix(rhs.facet().as_str());
            // Tags with a date-like facet after all other tags (`None` < `Some`),
            // in descending order by decimal digits encoded as ASCII chars
            lhs_date_like_suffix
                .map(Reverse)
                .cmp(&rhs_date_like_suffix.map(Reverse))
                // Tags without a facet before tags with a facet
                .then_with(|| lhs.has_facet().cmp(&rhs.has_facet()))
                .then_with(|| lhs.facet().cmp(rhs.facet()))
                // Tags with a label before tags without a label
                .then_with(|| rhs.has_label().cmp(&lhs.has_label()))
                .then_with(|| lhs.label().cmp(rhs.label()))
                // Tags with equal facets and labels by their properties
                // to ensure that all duplicates become adjacent
                .then_with(|| props_key(lhs.props()).cmp(props_key(rhs.props())))
        });
        self.tags.dedup();
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod proptests;
