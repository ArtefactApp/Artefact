//! Reads a mind map written as OPML (`<outline text="...">` nested) into a
//! tree. Only what the preview draws is read: the words and the nesting.

/// An idea and the ones under it.
#[derive(Debug, Default, PartialEq)]
pub struct Idea {
    pub text: String,
    pub kids: Vec<Idea>,
}

impl Idea {
    /// This idea and all under it.
    pub fn count(&self) -> usize {
        1 + self.kids.iter().map(Idea::count).sum::<usize>()
    }
}

/// The most ideas a preview draws.
const MOST: usize = 2000;
/// The deepest nesting read: deeper ideas sit at this depth.
const DEEPEST: usize = 24;

/// The map of an OPML file: its one top outline as the centre, or the file's
/// title over several. `None` when there is no outline.
pub fn parse(source: &str) -> Option<Idea> {
    let mut stack: Vec<Idea> = vec![Idea::default()];
    // Whether each open outline has a node on the stack (the deepest do not).
    let mut open: Vec<bool> = Vec::new();
    let mut title = String::new();
    let mut count = 0;
    let mut rest = source;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        if let Some(body) = rest.strip_prefix("!--") {
            rest = body.split_once("-->").map_or("", |(_, r)| r);
            continue;
        }
        let end = tag_end(rest)?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if tag == "title" {
            title = unescape(rest.split('<').next().unwrap_or("").trim());
        } else if tag.trim_end() == "/outline" {
            if open.pop() == Some(true) {
                close(&mut stack);
            }
        } else if let Some(attrs) = tag.strip_prefix("outline").filter(|a| a.is_empty() || a.starts_with([' ', '\t', '\r', '\n', '/'])) {
            let empty = attrs.ends_with('/');
            let keep = count < MOST && stack.len() <= DEEPEST;
            if count < MOST {
                count += 1;
                let text = attribute(attrs, "text").or_else(|| attribute(attrs, "title")).unwrap_or_default();
                stack.push(Idea { text, kids: Vec::new() });
                if empty || !keep {
                    close(&mut stack);
                }
            }
            if !empty {
                open.push(keep);
            }
        }
    }
    while stack.len() > 1 {
        close(&mut stack);
    }
    let mut top = stack.pop()?;
    match top.kids.len() {
        0 => None,
        1 => top.kids.pop(),
        _ => {
            top.text = if title.is_empty() { crate::i18n::tr("mindmap_title").into() } else { title };
            Some(top)
        }
    }
}

fn close(stack: &mut Vec<Idea>) {
    if stack.len() > 1
        && let Some(done) = stack.pop()
        && let Some(parent) = stack.last_mut()
    {
        parent.kids.push(done);
    }
}

/// Where the tag ends: the first `>` outside quotes.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
    }
    None
}

fn attribute(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        if key.trim() == name {
            return Some(unescape(value));
        }
        rest = next;
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest.find(';').filter(|e| *e <= 10).map(|e| (&rest[1..e], e));
        let c = entity.and_then(|(name, _)| match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let n = name.strip_prefix('#')?;
                let code = match n.strip_prefix('x') {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => n.parse().ok()?,
                };
                char::from_u32(code)
            }
        });
        match (c, entity) {
            (Some(c), Some((_, e))) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The tree of a flat map (the first node is the centre), for the preview of
/// an Excalidraw drawing.
pub fn from_nodes(nodes: &[crate::mock::MapNode]) -> Option<Idea> {
    fn build(nodes: &[crate::mock::MapNode], at: usize) -> Idea {
        Idea {
            text: nodes[at].text.clone(),
            kids: (0..nodes.len()).filter(|&k| nodes[k].parent == Some(at)).map(|k| build(nodes, k)).collect(),
        }
    }
    (!nodes.is_empty()).then(|| build(nodes, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_nest_and_unescape() {
        let map = parse(
            r#"<?xml version="1.0"?><opml><head><title>T</title></head><body>
            <!-- <outline text="no"/> -->
            <outline text="A &amp; B"><outline text="x > y"/><outline title="c&#33;"><outline text="d"/></outline></outline>
            </body></opml>"#,
        )
        .unwrap();
        assert_eq!(map.text, "A & B");
        assert_eq!(map.kids.len(), 2);
        assert_eq!(map.kids[0].text, "x > y");
        assert_eq!(map.kids[1].text, "c!");
        assert_eq!(map.count(), 4);
    }

    #[test]
    fn several_tops_hang_from_the_title_and_nothing_is_no_map() {
        let map = parse(r#"<opml><head><title>Plan</title></head><body><outline text="a"/><outline text="b"/></body></opml>"#).unwrap();
        assert_eq!((map.text.as_str(), map.kids.len()), ("Plan", 2));
        assert!(parse("<html><body>no</body></html>").is_none());
    }
}
