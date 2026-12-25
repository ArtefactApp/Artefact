//! Maps read from other tools' files: OPML (Kotlin `mindFromOpml`) and an
//! Excalidraw drawing (`mindFromExcalidraw`). Each gives the flat list of
//! ideas `mock::MindMap` keeps, the centre first.
//!
//! Nothing opens these files into a map yet: the file handlers live outside
//! this screen.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::Value;

use super::model::PALETTE;
use crate::mock::MapNode;

/// The most ideas under the centre.
const MOST: usize = 400;

struct Idea {
    text: String,
    kids: Vec<usize>,
}

/// The tree under `root`, flattened, each first branch with its colour and side.
fn flatten(ideas: &[Idea], root: usize) -> Vec<MapNode> {
    let mut out = vec![MapNode { text: ideas[root].text.clone(), parent: None, side: 0, color: 0x1C2433 }];
    let mut stack: Vec<(usize, usize, i8, u32)> = Vec::new();
    for (k, &kid) in ideas[root].kids.iter().enumerate().rev() {
        let side = if k % 2 == 0 { 1 } else { -1 };
        stack.push((kid, 0, side, PALETTE[k % PALETTE.len()].to_hex()));
    }
    while let Some((i, parent, side, color)) = stack.pop() {
        if out.len() > MOST {
            break;
        }
        let me = out.len();
        out.push(MapNode { text: ideas[i].text.clone(), parent: Some(parent), side, color });
        for &kid in ideas[i].kids.iter().rev() {
            stack.push((kid, me, side, color));
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|&e| e <= 10).and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => name
                    .strip_prefix("#x")
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The value of `name` among a tag's attributes.
fn attribute(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().rsplit(char::is_whitespace).next().unwrap_or("");
        let after = rest[eq + 1..].trim_start();
        let quote = after.chars().next().filter(|&c| c == '"' || c == '\'')?;
        let end = after[1..].find(quote)? + 1;
        if key.eq_ignore_ascii_case(name) {
            return Some(unescape(&after[1..end]));
        }
        rest = &after[end + 1..];
    }
    None
}

/// The map of an OPML file: its one top outline as the centre, else the
/// file's title with the outlines under it. `None` with no outline.
pub fn from_opml(xml: &str) -> Option<Vec<MapNode>> {
    let title = xml
        .split_once("<title>")
        .and_then(|(_, r)| r.split_once("</title>"))
        .map_or(String::new(), |(t, _)| unescape(t).trim().to_string());
    let mut ideas = vec![Idea { text: title, kids: Vec::new() }];
    let mut path = vec![0];
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        // The end of the tag, not counting a '>' inside quotes.
        let mut quote = None;
        let end = rest.char_indices().find_map(|(i, c)| match (quote, c) {
            (None, '"' | '\'') => {
                quote = Some(c);
                None
            }
            (Some(q), c) if c == q => {
                quote = None;
                None
            }
            (None, '>') => Some(i),
            _ => None,
        })?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if tag.trim_end().eq_ignore_ascii_case("/outline") {
            if path.len() > 1 {
                path.pop();
            }
        } else if tag.len() >= 7
            && tag.is_char_boundary(7)
            && tag[..7].eq_ignore_ascii_case("outline")
            && tag[7..].chars().next().is_none_or(|c| c.is_whitespace() || c == '/')
        {
            if ideas.len() > MOST + 1 {
                break;
            }
            let text = attribute(&tag[7..], "text").or_else(|| attribute(&tag[7..], "title")).unwrap_or_default();
            let me = ideas.len();
            ideas.push(Idea { text: text.replace('\n', " ").trim().to_string(), kids: Vec::new() });
            ideas[path[path.len() - 1]].kids.push(me);
            if !tag.ends_with('/') {
                path.push(me);
            }
        }
    }
    match ideas[0].kids.len() {
        0 => None,
        1 => Some(flatten(&ideas, ideas[0].kids[0])),
        _ => Some(flatten(&ideas, 0)),
    }
}

/// The map of an Excalidraw drawing: an idea for each shape with words and
/// each text on its own, joined along the arrows.
pub fn from_excalidraw(json: &str) -> Option<Vec<MapNode>> {
    let doc: Value = serde_json::from_str(json).ok()?;
    let all: Vec<&Value> =
        doc.get("elements")?.as_array()?.iter().filter(|e| e["isDeleted"].as_bool() != Some(true)).collect();
    let by_id: HashMap<&str, &Value> = all.iter().filter_map(|e| Some((e["id"].as_str()?, *e))).collect();
    let holder = |e: &Value| e["containerId"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let mut ideas: Vec<Idea> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for e in all.iter().filter(|e| e["type"] == "text") {
        let words = e["originalText"].as_str().filter(|s| !s.is_empty()).or_else(|| e["text"].as_str());
        let words = words.unwrap_or("").replace('\n', " ").trim().to_string();
        if words.is_empty() {
            continue;
        }
        let key = match holder(e) {
            // An arrow's label is left to the arrow.
            Some(h) if by_id.get(h.as_str()).is_some_and(|b| b["type"] == "arrow" || b["type"] == "line") => continue,
            Some(h) => h,
            None => e["id"].as_str().unwrap_or("").to_string(),
        };
        match index.get(&key) {
            Some(&i) => ideas[i].text = words,
            None => {
                index.insert(key, ideas.len());
                ideas.push(Idea { text: words, kids: Vec::new() });
            }
        }
    }
    if ideas.is_empty() || ideas.len() > MOST {
        return None;
    }
    let end = |e: &Value, side: &str| {
        let id = e[side]["elementId"].as_str()?;
        let id = by_id.get(id).and_then(|b| holder(b)).unwrap_or_else(|| id.to_string());
        index.get(&id).copied()
    };
    let edges: Vec<(usize, usize)> = all
        .iter()
        .filter(|e| e["type"] == "arrow")
        .filter_map(|e| Some((end(e, "startBinding")?, end(e, "endBinding")?)))
        .filter(|(a, b)| a != b)
        .collect();
    // The centre: of those no arrow points at, the one most arrows leave.
    let outgoing = |i: usize| edges.iter().filter(|e| e.0 == i).count();
    let root = (0..ideas.len())
        .filter(|&i| !edges.iter().any(|e| e.1 == i))
        .rev()
        .max_by_key(|&i| outgoing(i))
        .unwrap_or(0);
    let mut placed = HashSet::from([root]);
    let mut queue = VecDeque::from([root]);
    while let Some(at) = queue.pop_front() {
        for &(a, b) in &edges {
            if a == at && placed.insert(b) {
                ideas[a].kids.push(b);
                queue.push_back(b);
            }
        }
    }
    // What no arrow reached hangs from the centre.
    for i in 0..ideas.len() {
        if !placed.contains(&i) {
            ideas[root].kids.push(i);
        }
    }
    Some(flatten(&ideas, root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opml_outline_becomes_a_map() {
        let n = from_opml(r#"<opml><body><outline text="A &amp; B"><outline text="c"><outline text="d"/></outline></outline></body></opml>"#)
            .unwrap();
        assert_eq!(n.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["A & B", "c", "d"]);
        assert_eq!(n[2].parent, Some(1));
        assert!(from_opml("not a map").is_none());
    }

    #[test]
    fn excalidraw_arrows_join_the_ideas() {
        let json = r#"{"type":"excalidraw","elements":[
            {"id":"b","type":"text","text":"Child"},
            {"id":"a","type":"text","text":"Root"},
            {"id":"x","type":"arrow","startBinding":{"elementId":"a"},"endBinding":{"elementId":"b"}}]}"#;
        let n = from_excalidraw(json).unwrap();
        assert_eq!((n[0].text.as_str(), n[1].text.as_str(), n[1].parent), ("Root", "Child", Some(0)));
    }
}
