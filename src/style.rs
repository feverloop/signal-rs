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

pub fn parse_markdown(input: &str) -> Parsed {
    // Order matters: try multi-char delimiters before single-char so that
    // `**` is not consumed as two italic `*`s, and `||` not as two empty
    // monospaces.
    const DELIMS: &[(&str, Style)] = &[
        ("**", Style::Bold),
        ("||", Style::Spoiler),
        ("*", Style::Italic),
        ("`", Style::Monospace),
        ("~", Style::Strikethrough),
    ];

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut ranges: Vec<StyleRange> = Vec::new();
    let mut byte_idx = 0;
    let mut utf16_out: u32 = 0; // running UTF-16 offset in `out`

    while byte_idx < bytes.len() {
        // Try each delimiter, longest first.
        let mut matched: Option<(&'static str, Style)> = None;
        for (delim, style) in DELIMS {
            if input[byte_idx..].starts_with(delim) {
                matched = Some((delim, *style));
                break;
            }
        }

        if let Some((delim, style)) = matched {
            let after_open = byte_idx + delim.len();
            // Look for the matching close delim somewhere after.
            if let Some(rel_close) = find_matching_close(&input[after_open..], delim) {
                let close_start = after_open + rel_close;
                let inner = &input[after_open..close_start];
                let inner_utf16: u32 = inner.encode_utf16().count() as u32;

                let range_start = utf16_out;
                out.push_str(inner);
                utf16_out += inner_utf16;

                ranges.push(StyleRange {
                    start: range_start,
                    length: inner_utf16,
                    style,
                });
                byte_idx = close_start + delim.len();
                continue;
            }
            // No matching close: fall through to literal-byte path.
        }

        // Literal: copy one char and advance both indices.
        let ch_start = byte_idx;
        // Find next char boundary.
        let mut ch_end = ch_start + 1;
        while ch_end < bytes.len() && !input.is_char_boundary(ch_end) {
            ch_end += 1;
        }
        let ch_slice = &input[ch_start..ch_end];
        out.push_str(ch_slice);
        utf16_out += ch_slice.encode_utf16().count() as u32;
        byte_idx = ch_end;
    }

    Parsed { text: out, ranges }
}

/// Find the byte index of the first occurrence of `delim` in `haystack`
/// that is *not* a longer delim. For `*`, this means rejecting positions
/// where the next byte is also `*` (that would be `**`).
fn find_matching_close(haystack: &str, delim: &str) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let dlen = delim.len();
    let mut i = 0;
    while i + dlen <= bytes.len() {
        if &haystack[i..i + dlen] == delim {
            // Reject if this would actually be a longer delim.
            // Bold (**) is a longer form of italic (*).
            // Spoiler (||) is unique (no shorter form).
            if delim == "*"
                && (bytes.get(i + 1).copied() == Some(b'*')
                    || (i > 0 && bytes.get(i - 1).copied() == Some(b'*')))
            {
                i += 1;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(start: u32, length: u32, style: Style) -> StyleRange {
        StyleRange { start, length, style }
    }

    #[test]
    fn plain_text_no_ranges() {
        let p = parse_markdown("hello world");
        assert_eq!(p.text, "hello world");
        assert!(p.ranges.is_empty());
    }

    #[test]
    fn single_bold() {
        let p = parse_markdown("hello **world** !");
        assert_eq!(p.text, "hello world !");
        assert_eq!(p.ranges, vec![r(6, 5, Style::Bold)]);
    }

    #[test]
    fn single_italic_not_bold() {
        let p = parse_markdown("a *b* c");
        assert_eq!(p.text, "a b c");
        assert_eq!(p.ranges, vec![r(2, 1, Style::Italic)]);
    }

    #[test]
    fn monospace_and_strike_and_spoiler() {
        let p = parse_markdown("`code` ~strike~ ||spoiler||");
        assert_eq!(p.text, "code strike spoiler");
        assert_eq!(
            p.ranges,
            vec![
                r(0, 4, Style::Monospace),
                r(5, 6, Style::Strikethrough),
                r(12, 7, Style::Spoiler),
            ]
        );
    }

    #[test]
    fn unmatched_delim_is_literal() {
        let p = parse_markdown("hello *world");
        assert_eq!(p.text, "hello *world");
        assert!(p.ranges.is_empty());
    }

    #[test]
    fn utf16_indices_with_emoji() {
        // "😀" is one Rust char, two UTF-16 code units, four UTF-8 bytes.
        let p = parse_markdown("😀**hi**");
        assert_eq!(p.text, "😀hi");
        // Start = 2 (the emoji), length = 2 ("hi").
        assert_eq!(p.ranges, vec![r(2, 2, Style::Bold)]);
    }

    #[test]
    fn utf16_indices_with_combining_diacritic() {
        // "é" written as e + U+0301 is two chars, two UTF-16 code units.
        let p = parse_markdown("e\u{0301}**x**");
        assert_eq!(p.text, "e\u{0301}x");
        assert_eq!(p.ranges, vec![r(2, 1, Style::Bold)]);
    }

    #[test]
    fn multiple_styles_in_one_message() {
        let p = parse_markdown("**bold** and *italic*");
        assert_eq!(p.text, "bold and italic");
        assert_eq!(
            p.ranges,
            vec![
                r(0, 4, Style::Bold),
                r(9, 6, Style::Italic),
            ]
        );
    }

    #[test]
    fn style_to_proto_variant_maps_correctly() {
        let rng = r(0, 4, Style::Bold).to_proto();
        assert_eq!(rng.start, Some(0));
        assert_eq!(rng.length, Some(4));
    }
}
