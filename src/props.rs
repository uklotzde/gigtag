// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

//! Named properties

use derive_more::{Display, Error};

use crate::StringTyped;

/// Check if the given name is valid.
///
/// An empty name is valid.
#[must_use]
pub fn is_name_valid(name: &str) -> bool {
    crate::is_valid_component(name)
}

/// Check if the given name is empty.
#[must_use]
pub const fn is_name_empty(name: &str) -> bool {
    name.is_empty()
}

/// Common trait for names.
pub trait Name: StringTyped + Default + PartialEq {
    /// [`is_name_valid()`]
    #[must_use]
    fn is_valid(&self) -> bool {
        is_name_valid(self.as_ref())
    }

    /// [`is_name_empty()`]
    #[must_use]
    fn is_empty(&self) -> bool {
        is_name_empty(self.as_ref())
    }
}

impl<T> Name for T where T: StringTyped + Default + PartialEq {}

/// Common trait for values
pub trait Value: StringTyped + Default + PartialEq {}

impl<T> Value for T where T: StringTyped + Default + PartialEq {}

/// Reason why a name and a value do not form a valid [`Property`]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, Error)]
pub enum InvalidPropertyError {
    /// The name is empty.
    #[display("missing property name")]
    EmptyName,

    /// The name is invalid, see also [`is_name_valid()`].
    #[display("invalid property name")]
    InvalidName,
}

/// A valid, named property
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property<N, V> {
    name: N,
    value: V,
}

impl<N, V> Property<N, V>
where
    N: Name,
{
    /// Create a property.
    ///
    /// # Errors
    ///
    /// Returns an [`InvalidPropertyError`] if the name is empty or invalid.
    pub fn new(name: N, value: V) -> Result<Self, InvalidPropertyError> {
        if name.is_empty() {
            return Err(InvalidPropertyError::EmptyName);
        }
        if !name.is_valid() {
            return Err(InvalidPropertyError::InvalidName);
        }
        Ok(Self { name, value })
    }

    /// Return the valid, non-empty name.
    #[must_use]
    pub const fn name(&self) -> &N {
        &self.name
    }

    /// Return the value.
    #[must_use]
    pub const fn value(&self) -> &V {
        &self.value
    }

    /// Dissolve the property into its name and value.
    #[must_use]
    pub fn into_parts(self) -> (N, V) {
        let Self { name, value } = self;
        (name, value)
    }
}
