// SPDX-FileCopyrightText: The gigtag authors
// SPDX-License-Identifier: MPL-2.0

//! Documentation and specification

#![expect(
    rustdoc::invalid_rust_codeblocks,
    reason = "code blocks in README.md are not Rust code, e.g. license comments"
)]
#![expect(
    clippy::doc_markdown,
    reason = "README.md is written for a general audience"
)]
#![doc = include_str!("../README.md")]
