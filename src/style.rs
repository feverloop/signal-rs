//! Markdown → Signal BodyRange parser.
//!
//! Parses a subset of markdown delimiters (`**bold**`, `*italic*`,
//! `` `mono` ``, `~strike~`, `||spoiler||`) into a vector of
//! `StyleRange` values whose `start` and `length` are **UTF-16 code
//! unit** offsets, matching Signal's wire format for `BodyRange`.
//!
//! The output text has the delimiters removed; the ranges index into
//! the cleaned text.

use crate::crypto::provisioning::proto;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Spoiler,
    Strikethrough,
    Monospace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleRange {
    pub start: u32,
    pub length: u32,
    pub style: Style,
}

#[derive(Debug)]
pub struct Parsed {
    pub text: String,
    pub ranges: Vec<StyleRange>,
}

impl From<Style> for proto::body_range::Style {
    fn from(s: Style) -> Self {
        match s {
            Style::Bold => proto::body_range::Style::Bold,
            Style::Italic => proto::body_range::Style::Italic,
            Style::Spoiler => proto::body_range::Style::Spoiler,
            Style::Strikethrough => proto::body_range::Style::Strikethrough,
            Style::Monospace => proto::body_range::Style::Monospace,
        }
    }
}

impl StyleRange {
    pub fn to_proto(&self) -> proto::BodyRange {
        let style_enum: proto::body_range::Style = self.style.into();
        proto::BodyRange {
            start: Some(self.start),
            length: Some(self.length),
            associated_value: Some(proto::body_range::AssociatedValue::Style(style_enum as i32)),
        }
    }
}

pub fn parse_markdown(_input: &str) -> Parsed {
    // Implemented in Task A4.
    unimplemented!("see Task A4")
}
