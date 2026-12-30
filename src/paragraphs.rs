//! Shared cover scanner. The vocabulary never participates in segmentation.
use std::ops::Range;

pub fn ranges(text: &str) -> Vec<Range<usize>> {
    scan(text, false).collect()
}

/// Possible boundaries within a selected section. Only a complete flora
/// reading can end a declaration early at one of these positions.
pub fn candidates(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    scan(text, true)
}

fn scan(text: &str, sequence: bool) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut cursor = 0;
    std::iter::from_fn(move || {
        while cursor < text.len() {
            let rest = text[cursor..].trim_start();
            if rest.is_empty() {
                break;
            }
            cursor = text.len() - rest.len();
            if rest.starts_with("//") && !rest.starts_with("///") {
                cursor += rest.find('\n').unwrap_or(rest.len());
                continue;
            }
            let start = cursor;
            let baseline = text[..start].rsplit('\n').next().unwrap().len();
            let mut stack = vec![];
            let mut end = start;
            let mut first = true;
            while cursor < text.len() {
                let rest = &text[cursor..];
                let c = rest.as_bytes()[0];
                if c == b'\n' {
                    let next = rest.trim_start_matches([' ', '\t', '\n', '\r']);
                    let gap = &rest[..rest.len() - next.len()];
                    cursor = text.len() - next.len();
                    let indent = gap.rsplit('\n').next().unwrap().len();
                    if stack.is_empty()
                        && (sequence
                            || indent < baseline
                            || (gap.bytes().filter(|&b| b == b'\n').count() > 1
                                && indent == baseline))
                    {
                        break;
                    }
                    first = true;
                    continue;
                }
                if c.is_ascii_whitespace() {
                    cursor += 1;
                    continue;
                }
                if rest.starts_with("//") {
                    cursor += rest.find('\n').unwrap_or(rest.len());
                    if cursor > start && end == start {
                        end = cursor
                    }
                    continue;
                }
                if first && rest.starts_with(":::") {
                    cursor += rest.find('\n').unwrap_or(rest.len());
                    while cursor < text.len() {
                        cursor += 1;
                        let line = text[cursor..].split('\n').next().unwrap();
                        cursor += line.len();
                        if line.trim().strip_prefix(":::").is_some_and(|s| {
                            s.trim().is_empty() || s.trim_start().starts_with("//")
                        }) {
                            break;
                        }
                    }
                } else if let Some(len) = literal(rest) {
                    cursor += len;
                } else {
                    match c {
                        b'(' => stack.push(b')'),
                        b'[' => stack.push(b']'),
                        b'{' => stack.push(b'}'),
                        b')' | b']' | b'}' => {
                            stack.pop();
                        }
                        _ => {}
                    }
                    cursor += rest.chars().next().unwrap().len_utf8();
                }
                first = false;
                end = cursor;
                if sequence && c == b'}' && stack.is_empty() {
                    break;
                }
            }
            if end > start {
                return Some(start..end);
            }
        }
        None
    })
}

fn literal(s: &str) -> Option<usize> {
    if let Some(raw) = s.strip_prefix('r') {
        let n = raw.bytes().take_while(|&b| b == b'#').count();
        if raw[n..].starts_with('"') {
            let closing = format!("\"{}", "#".repeat(n));
            return Some(
                s[n + 2..]
                    .find(&closing)
                    .map_or(s.len(), |i| i + n + 2 + closing.len()),
            );
        }
    }
    let quote = s.as_bytes()[0];
    if !matches!(quote, b'"' | 39 | 96) {
        return None;
    }
    let n = s.bytes().take_while(|&b| b == quote).count();
    if quote == 39 && n == 1 {
        let body = s[1..].strip_prefix('\\').unwrap_or(&s[1..]);
        let len = body.chars().next()?.len_utf8();
        return body[len..]
            .starts_with('\'')
            .then_some(s.len() - body.len() + len + 1);
    }
    if quote == b'"' && n == 2 {
        return Some(2);
    }
    let mut i = n;
    while i < s.len() {
        if n == 1 && s.as_bytes()[i] == b'\\' {
            i += 2;
            continue;
        }
        if s.as_bytes()[i] == quote {
            let count = s.as_bytes()[i..]
                .iter()
                .take_while(|&&b| b == quote)
                .count();
            if count == n || n == 1 {
                return Some(i + n);
            }
            i += count;
        } else {
            i += 1
        }
    }
    Some(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_balances_nested_literals_fences_and_indentation() {
        let source = "foo { // }\n  r##\"}\"##\n\n  :::\n  [0,2)\n  :::\n  '}'\n}\n\nbar:\n\n  deeper\n\nbaz";
        let parts: Vec<_> = ranges(source).into_iter().map(|r| &source[r]).collect();
        assert_eq!(parts.len(), 3);
        assert!(parts[0].ends_with("\n}"));
        assert_eq!(&parts[1..], ["bar:\n\n  deeper", "baz"]);
    }
}
