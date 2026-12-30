//! Translate only Tree-sitter comment attachments. Each retained line
//! includes its original line ending, but no indentation or Rust marker.
use bloom_flora_sdk::{DeclarationRegion, RegionMode, Span, directives};
use bloom_outline::AttachmentKind;
use std::ops::Range;

pub fn discover(text: &str, item: &bloom_outline::Item) -> Vec<DeclarationRegion> {
    let mut regions = vec![];
    let mut lines: Vec<Range<usize>> = vec![];
    let mut standalone = false;
    for a in &item.attachments {
        let start = a.range.start;
        if a.kind == AttachmentKind::Annotation || !text[start..].starts_with("//") {
            continue;
        }
        let before = &text[..start];
        let bol = before.rfind('\n').map_or(0, |i| i + 1);
        if !text[bol..start].trim().is_empty() {
            continue;
        }
        let detached = a.kind == AttachmentKind::StandaloneComment;
        if lines
            .last()
            .is_some_and(|last| last.end != bol || standalone != detached)
        {
            extract(text, item.range.start, &lines, standalone, &mut regions);
            lines.clear();
        }
        standalone = detached;
        let end = text[start..]
            .find('\n')
            .map_or(text.len(), |i| start + i + 1);
        let prefix = if text[start..].starts_with("///") && !text[start..].starts_with("////") {
            3
        } else {
            2
        };
        let body = start + prefix;
        let space = usize::from(text[body..].starts_with(' '));
        lines.push(body + space..end);
    }
    extract(text, item.range.start, &lines, standalone, &mut regions);
    regions
}

fn extract(
    text: &str,
    origin: usize,
    lines: &[Range<usize>],
    standalone: bool,
    regions: &mut Vec<DeclarationRegion>,
) {
    if lines.is_empty() {
        return;
    }
    let body: String = lines.iter().map(|r| &text[r.clone()]).collect();
    if !body.contains("{bloom") {
        return;
    }
    let found = if standalone {
        directives::reject_standalone(&body)
    } else {
        directives::extract(&body).1
    };
    // Directive bodies and errors are whole lines. A selector is always
    // contained in one opener. Return spans relative to the owning item.
    let mut offset = 0;
    let starts: Vec<_> = lines
        .iter()
        .map(|line| {
            let start = offset;
            offset += line.len();
            start
        })
        .collect();
    let map = |r: Span| {
        let start = r.start as usize;
        let end = r.end as usize;
        let first = starts.partition_point(|&s| s <= start) - 1;
        let last = starts.partition_point(|&s| s < end).max(first + 1);
        (first..last)
            .map(|i| {
                let base = lines[i].start - origin;
                Span {
                    start: (base + start.saturating_sub(starts[i])) as u32,
                    end: (base + (end - starts[i]).min(lines[i].len())) as u32,
                }
            })
            .collect::<Vec<_>>()
    };
    for mut region in found {
        region.ranges = region.ranges.into_iter().flat_map(map).collect();
        if let RegionMode::Selected(selector) = &mut region.mode {
            *selector = map(*selector)[0];
        }
        regions.push(region);
    }
}
