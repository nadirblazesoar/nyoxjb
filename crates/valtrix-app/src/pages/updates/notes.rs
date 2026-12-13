// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Release notes: the small Markdown subset the project's releases use (headings,
//! bullets, paragraphs, bold, code, links), parsed and painted in the app's style.

use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, RichText, Ui};

use crate::theme::*;
use crate::widgets::sb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Bold,
    Code,
}

type Spans = Vec<(String, Style)>;

#[derive(Debug, PartialEq)]
enum Block {
    Heading(String),
    /// Nesting level (0 = top) and the text.
    Bullet(usize, Spans),
    Para(Spans),
}

/// Paints the notes; `false` when there is nothing to show besides release-page links.
pub fn show(ui: &mut Ui, markdown: &str) -> bool {
    let blocks = parse(markdown);
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading(text) => {
                if i > 0 {
                    ui.add_space(6.0);
                }
                ui.label(sb(text, 13.0).color(accent_hi()));
            }
            Block::Bullet(level, spans) => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    ui.add_space(2.0 + 14.0 * *level as f32);
                    ui.label(RichText::new("•").size(12.5).color(accent()));
                    paragraph(ui, spans);
                });
            }
            Block::Para(spans) => paragraph(ui, spans),
        }
    }
    !blocks.is_empty()
}

fn paragraph(ui: &mut Ui, spans: &Spans) {
    let mut job = LayoutJob::default();
    for (text, style) in spans {
        let mut f = TextFormat::simple(FontId::proportional(12.5), skin().text_dim);
        match style {
            Style::Plain => {}
            Style::Bold => {
                f.font_id = semibold(12.5);
                f.color = skin().text;
            }
            Style::Code => {
                f.color = skin().text;
                f.background = skin().bg3;
            }
        }
        job.append(text, 0.0, f);
    }
    ui.add(egui::Label::new(job).wrap());
}

/// Left out: the VirusTotal section, the "Full Changelog" compare link (both are on the
/// release page) and GitHub's "What's Changed" heading (the card has its own caption).
fn parse(markdown: &str) -> Vec<Block> {
    enum Open {
        Bullet(usize),
        Para,
    }
    fn flush(open: &mut Option<(Open, String)>, out: &mut Vec<Block>) {
        match open.take() {
            Some((Open::Bullet(level), text)) => out.push(Block::Bullet(level, inline(&text))),
            Some((Open::Para, text)) => out.push(Block::Para(inline(&text))),
            None => {}
        }
    }

    let mut out = Vec::new();
    let mut open: Option<(Open, String)> = None;
    let mut skipping = false;
    for raw in markdown.lines() {
        let line = raw.trim();
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            flush(&mut open, &mut out);
            let text: String = inline(line[hashes..].trim()).into_iter().map(|(s, _)| s).collect();
            skipping = text.eq_ignore_ascii_case("VirusTotal");
            if !skipping && !text.eq_ignore_ascii_case("What's Changed") {
                out.push(Block::Heading(text));
            }
        } else if line.is_empty() || line.starts_with("**Full Changelog**") {
            flush(&mut open, &mut out);
        } else if skipping {
        } else if let Some(text) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            flush(&mut open, &mut out);
            let indent = raw.len() - raw.trim_start().len();
            open = Some((Open::Bullet((indent / 2).min(3)), text.trim().to_owned()));
        } else if let Some((_, text)) = &mut open {
            // A hard-wrapped line continues the block above.
            text.push(' ');
            text.push_str(line);
        } else {
            open = Some((Open::Para, line.to_owned()));
        }
    }
    flush(&mut open, &mut out);
    // A heading whose whole content was left out.
    let mut i = 0;
    while i < out.len() {
        if matches!(out[i], Block::Heading(_)) && i + 1 == out.len() {
            out.pop();
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    out
}

/// `**bold**`, `` `code` `` and `[text](url)` (the text only); unclosed marks stay as typed.
fn inline(text: &str) -> Spans {
    fn push(out: &mut Spans, text: &str, style: Style) {
        match out.last_mut() {
            Some((last, s)) if *s == style => last.push_str(text),
            _ if text.is_empty() => {}
            _ => out.push((text.to_owned(), style)),
        }
    }

    let mut out = Spans::new();
    let mut bold = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let style = if bold { Style::Bold } else { Style::Plain };
        if let Some(after) = rest.strip_prefix("**") {
            if bold || after.contains("**") {
                bold = !bold;
                rest = after;
                continue;
            }
        } else if c == '`' {
            let ticks = rest.bytes().take_while(|b| *b == b'`').count();
            let (fence, after) = rest.split_at(ticks);
            if let Some(end) = after.find(fence) {
                let code = &after[..end];
                // CommonMark: one space of padding lets the code itself hold a backtick.
                let code = code
                    .strip_prefix(' ')
                    .and_then(|c| c.strip_suffix(' '))
                    .filter(|c| !c.is_empty())
                    .unwrap_or(code);
                push(&mut out, code, Style::Code);
                rest = &after[end + ticks..];
            } else {
                push(&mut out, fence, style);
                rest = after;
            }
            continue;
        } else if c == '[' {
            let link = rest[1..]
                .split_once("](")
                .and_then(|(label, tail)| Some((label, tail.split_once(')')?.1)))
                .filter(|(label, _)| !label.contains(['[', ']']));
            if let Some((label, after)) = link {
                push(&mut out, label, style);
                rest = after;
                continue;
            }
        }
        push(&mut out, &rest[..c.len_utf8()], style);
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str, style: Style) -> (String, Style) {
        (text.to_owned(), style)
    }

    #[test]
    fn headings_bullets_and_wrapped_lines() {
        let got = parse("### Changed\n\n- **Overlay**: first\n  second line\n  - nested\n- next\n\nText\nmore");
        assert_eq!(
            got,
            vec![
                Block::Heading("Changed".into()),
                Block::Bullet(
                    0,
                    vec![s("Overlay", Style::Bold), s(": first second line", Style::Plain)]
                ),
                Block::Bullet(1, vec![s("nested", Style::Plain)]),
                Block::Bullet(0, vec![s("next", Style::Plain)]),
                Block::Para(vec![s("Text more", Style::Plain)]),
            ]
        );
    }

    #[test]
    fn release_page_links_are_left_out() {
        let v022 = "**Full Changelog**: https://github.com/a/b/compare/v0.2.1...v0.2.2\n\n### VirusTotal\n\n\
                    - `valtrix.exe` (0 / 69 engines flag `valtrix.exe`): https://www.virustotal.com/gui/file/90";
        assert_eq!(parse(v022), vec![]);
        let with_notes = format!("### Fixed\n\n- A bug\n\n{v022}");
        assert_eq!(parse(&with_notes).len(), 2);
    }

    #[test]
    fn inline_marks() {
        assert_eq!(
            inline("keys `` ` ``, `[` and [the site](https://x.y)"),
            vec![
                s("keys ", Style::Plain),
                s("`", Style::Code),
                s(", ", Style::Plain),
                s("[", Style::Code),
                s(" and the site", Style::Plain),
            ]
        );
        assert_eq!(inline("2 ** 3 ` [x] ≤4"), vec![s("2 ** 3 ` [x] ≤4", Style::Plain)]);
    }
}
