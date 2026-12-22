//! The "What's new" dialog: CHANGELOG.md, built into the app, as blocks of styled text.
use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

pub const TITLE: &str = "What's new";
pub const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 2 is a release, 3 a group such as "Added".
    Heading(u8),
    /// Nesting depth, 0 for a top-level item.
    Bullet(u8),
    /// Further text of a list item, or plain text.
    Paragraph(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Bold,
    Italic,
    Code,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    /// Without Markdown markers.
    pub text: String,
    /// Byte ranges of `text`; they may nest.
    pub spans: Vec<(Range<usize>, Style)>,
}

/// The releases of a changelog, in file order (newest first). The file's own title and introduction
/// are left out, and so is a heading with nothing under it.
pub fn blocks(markdown: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut block = Block {
        kind: Kind::Paragraph(0),
        text: String::new(),
        spans: Vec::new(),
    };
    let mut open: Vec<usize> = Vec::new();
    let mut lists = 0_u8;
    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                flush(&mut out, &mut block, Kind::Heading(heading_level(level)));
            }
            Event::Start(Tag::List(_)) => {
                flush(&mut out, &mut block, Kind::Paragraph(lists));
                lists += 1;
            }
            Event::Start(Tag::Item) => flush(&mut out, &mut block, Kind::Bullet(lists.saturating_sub(1))),
            // The first paragraph of an item keeps the bullet.
            Event::Start(Tag::Paragraph) if !block.text.is_empty() => {
                flush(&mut out, &mut block, Kind::Paragraph(lists))
            }
            Event::End(TagEnd::Heading(_) | TagEnd::Item) => flush(&mut out, &mut block, Kind::Paragraph(lists)),
            Event::End(TagEnd::List(_)) => lists = lists.saturating_sub(1),
            Event::End(TagEnd::Paragraph) if lists == 0 => flush(&mut out, &mut block, Kind::Paragraph(0)),
            Event::Start(Tag::Strong | Tag::Emphasis | Tag::Link { .. }) => open.push(block.text.len()),
            Event::End(tag @ (TagEnd::Strong | TagEnd::Emphasis | TagEnd::Link)) => {
                let style = match tag {
                    TagEnd::Strong => Style::Bold,
                    TagEnd::Emphasis => Style::Italic,
                    _ => Style::Link,
                };
                if let Some(start) = open.pop() {
                    block.spans.push((start..block.text.len(), style));
                }
            }
            Event::Code(code) => {
                let start = block.text.len();
                block.text.push_str(&code);
                block.spans.push((start..block.text.len(), Style::Code));
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => block.text.push_str(&text),
            Event::SoftBreak | Event::HardBreak => block.text.push(' '),
            _ => {}
        }
    }
    flush(&mut out, &mut block, Kind::Paragraph(0));
    releases_only(out)
}

/// Finish the block being built and start one of kind `next`.
fn flush(out: &mut Vec<Block>, block: &mut Block, next: Kind) {
    if !block.text.trim().is_empty() {
        out.push(block.clone());
    }
    block.kind = next;
    block.text.clear();
    block.spans.clear();
}

fn heading_level(level: HeadingLevel) -> u8 {
    level as u8
}

/// Drop everything before the first release heading and headings without content; unwrap the
/// `[version]` brackets of Keep a Changelog.
fn releases_only(blocks: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let first = blocks.iter().position(|b| b.kind == Kind::Heading(2));
    for mut block in blocks.into_iter().skip(first.unwrap_or(0)) {
        if let Kind::Heading(level) = block.kind {
            while matches!(out.last(), Some(Block { kind: Kind::Heading(l), .. }) if *l >= level) {
                out.pop();
            }
            block.text = block.text.replace(['[', ']'], "");
            block.spans.clear();
        }
        out.push(block);
    }
    while matches!(
        out.last(),
        Some(Block {
            kind: Kind::Heading(_),
            ..
        })
    ) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n## [v2] — today\n\n### Added\n\n\
        - **Bold `code`** and a [link](https://example.org)\n  wrapped line, *slanted*.\n  - nested\n\n\
        ### Empty\n\n## [v1]\n\n- old\n";

    fn styled(block: &Block) -> Vec<(&str, Style)> {
        block.spans.iter().map(|(r, s)| (&block.text[r.clone()], *s)).collect()
    }

    #[test]
    fn releases_newest_first_without_intro_or_empty_headings() {
        let blocks = blocks(SAMPLE);
        let got: Vec<_> = blocks.iter().map(|b| (b.kind, b.text.as_str())).collect();
        assert_eq!(
            got,
            [
                (Kind::Heading(2), "v2 — today"),
                (Kind::Heading(3), "Added"),
                (Kind::Bullet(0), "Bold code and a link wrapped line, slanted."),
                (Kind::Bullet(1), "nested"),
                (Kind::Heading(2), "v1"),
                (Kind::Bullet(0), "old"),
            ]
        );
        assert_eq!(
            styled(&blocks[2]),
            [
                ("code", Style::Code),
                ("Bold code", Style::Bold),
                ("link", Style::Link),
                ("slanted", Style::Italic),
            ]
        );
    }

    #[test]
    fn the_shipped_changelog_leaves_no_markers() {
        let blocks = blocks(CHANGELOG);
        assert_eq!(blocks[0].kind, Kind::Heading(2));
        assert!(blocks.iter().any(|b| b.text.starts_with("v0.1.4")));
        for b in &blocks {
            // Markers inside `code` are part of the text.
            let mut plain = b.text.clone().into_bytes();
            for (range, style) in &b.spans {
                if *style == Style::Code {
                    plain[range.clone()].fill(b' ');
                }
            }
            let plain = String::from_utf8(plain).unwrap();
            assert!(
                !plain.contains("**") && !plain.contains('`') && !plain.contains("]("),
                "{plain}"
            );
            assert!(!plain.starts_with('#'), "{plain}");
        }
    }
}
