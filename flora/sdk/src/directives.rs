//! Keep the document byte-for-byte aligned while hiding directive bodies
//! from the heading and code-block pass.
use crate::{DeclarationRegion, RegionMode, Span};
use pulldown_cmark::{Event, Parser as Markdown, Tag};
fn span(r: std::ops::Range<usize>) -> Span {
    Span {
        start: r.start as u32,
        end: r.end as u32,
    }
}

fn opener(line: &str) -> Option<(&str, &str, bool)> {
    let line = line.trim_end();
    let marker = line.chars().next()?;
    if !matches!(marker, ':' | '`') {
        return None;
    }
    let rest = line.trim_start_matches(marker);
    let fence = &line[..line.len() - rest.len()];
    if fence.len() < 3 {
        return None;
    }
    if let Some(args) = rest.strip_prefix("{bloom}") {
        Some((fence, args.trim(), false))
    } else {
        rest.strip_prefix("{bloom:link}")
            .map(|args| (fence, args.trim(), true))
    }
}

pub fn extract(text: &str) -> (String, Vec<DeclarationRegion>) {
    scan(text, false)
}

/// Diagnose directives in a standalone comment using the same Markdown
/// exclusions and fence boundaries as discovery.
pub fn reject_standalone(text: &str) -> Vec<DeclarationRegion> {
    scan(text, true).1
}

fn scan(text: &str, standalone: bool) -> (String, Vec<DeclarationRegion>) {
    let mut protected = Markdown::new(text)
        .into_offset_iter()
        .filter_map(|(event, r)| match event {
            Event::Start(Tag::CodeBlock(_))
                if text[r.clone()].starts_with('`')
                    && opener(text[r.clone()].lines().next()?).is_some() =>
            {
                None
            }
            Event::Start(
                Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::BlockQuote(_) | Tag::List(_),
            ) => Some(r),
            _ => None,
        })
        .peekable();
    let mut regions = vec![];
    let mut masked = text.as_bytes().to_vec();
    let mut lines = text.split_inclusive('\n').scan(0, |offset, line| {
        let start = *offset;
        *offset += line.len();
        Some((start, line))
    });
    while let Some((start, line)) = lines.next() {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if indent > 3 {
            continue;
        }
        while protected.peek().is_some_and(|r| r.end <= start + indent) {
            protected.next();
        }
        if protected
            .peek()
            .is_some_and(|r| r.contains(&(start + indent)))
        {
            continue;
        }
        let misplaced = || {
            DeclarationRegion {
            ranges: vec![span(start + indent..start + line.trim_end().len())],
            mode: RegionMode::Invalid("Bloom directive in a standalone comment. Attach the comment to a following Rust item.".into()),
        }
        };
        let Some((fence, args, link)) = opener(trimmed) else {
            if standalone
                && trimmed
                    .trim_end()
                    .strip_prefix("{bloom:link}`")
                    .is_some_and(|s| s.ends_with('`'))
            {
                regions.push(misplaced());
            }
            continue;
        };
        let body = start + line.len();
        let mut end = text.len();
        let mut close = None;
        let mut nested = None;
        for (pos, next) in lines.by_ref() {
            let clean = next.trim();
            if clean.starts_with(fence)
                && clean
                    .trim_start_matches(fence.as_bytes()[0] as char)
                    .is_empty()
            {
                close = Some(pos);
                end = pos + next.len();
                break;
            }
            if opener(clean).is_some_and(|(_, _, is_link)| !is_link) {
                nested.get_or_insert(pos..pos + next.trim_end().len());
            }
        }
        for b in &mut masked[start..end] {
            if *b != b'\n' && *b != b'\r' {
                *b = b' ';
            }
        }
        if standalone && (link || (nested.is_none() && close.is_some())) {
            regions.push(misplaced());
            continue;
        }
        if link {
            continue;
        }
        let (range, mode) = match (nested, close) {
            (Some(line), _) => (
                line,
                RegionMode::Invalid("Nested Bloom declaration directive".into()),
            ),
            (_, None) => (
                start + indent..start + line.trim_end().len(),
                RegionMode::Invalid("Missing closing fence".into()),
            ),
            (_, Some(stop)) if args.is_empty() => (body..stop, RegionMode::Paragraphs),
            (_, Some(stop)) => {
                let end = start + line.trim_end().len();
                (
                    body..stop,
                    RegionMode::Selected(span(end - args.len()..end)),
                )
            }
        };
        regions.push(DeclarationRegion {
            ranges: vec![span(range)],
            mode,
        });
    }
    (
        String::from_utf8(masked).expect("only complete lines are masked"),
        regions,
    )
}
