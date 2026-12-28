//! Text inside fill patterns and soft masks. Redaction reads the text a page writes, not what a
//! pattern or a mask draws, so it can't tell which of theirs lies under a mark. Failing safe, a
//! marked page's patterns and soft masks lose all their text: on copies, so that other pages keep
//! the originals.

use std::collections::HashMap;

use pdfcraft_content::{Op, serialize_ops};
use pdfcraft_cos::{CosError, Dict, Document, ObjRef, Object, Stream};

use crate::interp::MAX_DEPTH;

struct Strip<'a> {
    doc: &'a mut Document,
    /// Replaced pattern and graphics state entries, and forms, for [`crate::interp::unlink_doomed`].
    retired: &'a mut Vec<Object>,
    doomed: &'a mut Vec<ObjRef>,
    done: HashMap<(ObjRef, bool), Option<ObjRef>>,
    /// Streams being copied: the number their copy will have, and whether a cycle already uses it.
    open: HashMap<(ObjRef, bool), (ObjRef, bool)>,
}

fn refused(detail: &str) -> CosError {
    CosError::Syntax { offset: 0, detail: format!("redaction could not clean a pattern or soft mask: {detail}") }
}

/// Point every pattern and soft mask reachable from `res` that holds text at a copy without it.
/// Returns whether `res` changed.
pub(crate) fn strip_text(doc: &mut Document, res: &mut Dict, retired: &mut Vec<Object>, doomed: &mut Vec<ObjRef>) -> Result<bool, CosError> {
    Strip { doc, retired, doomed, done: HashMap::new(), open: HashMap::new() }.resources(res, false)
}

impl Strip<'_> {
    fn entries(&self, res: &Dict, key: &[u8]) -> Dict {
        res.get(key).and_then(|o| self.doc.resolve(o).as_dict().cloned()).unwrap_or_default()
    }

    /// `text` says whether `res` belongs to a pattern or mask, whose own text goes.
    fn resources(&mut self, res: &mut Dict, text: bool) -> Result<bool, CosError> {
        let mut changed = false;
        for category in [&b"XObject"[..], b"Pattern", b"ExtGState"] {
            let mut entries = self.entries(res, category);
            let list: Vec<(Vec<u8>, Object)> = entries.iter().map(|(n, v)| (n.to_vec(), v.clone())).collect();
            let mut replaced = false;
            for (name, value) in list {
                let new = match category {
                    b"XObject" => {
                        let Some(r) = value.as_ref() else { continue };
                        let Some(copy) = self.stream(r, text)? else { continue };
                        self.doomed.push(r);
                        Object::Ref(copy)
                    }
                    b"Pattern" => {
                        let Some(r) = value.as_ref() else { continue };
                        let Some(copy) = self.stream(r, true)? else { continue };
                        self.retired.push(value);
                        Object::Ref(copy)
                    }
                    _ => {
                        let Some(mut state) = self.doc.resolve(&value).as_dict().cloned() else { continue };
                        let mut mask = self.entries(&state, b"SMask");
                        let Some(group) = mask.get(b"G").and_then(Object::as_ref) else { continue };
                        let Some(copy) = self.stream(group, true)? else { continue };
                        mask.set(b"G".to_vec(), Object::Ref(copy));
                        state.set(b"SMask".to_vec(), Object::Dict(mask));
                        self.retired.push(value);
                        Object::Dict(state)
                    }
                };
                entries.set(name, new);
                replaced = true;
            }
            if replaced {
                res.set(category.to_vec(), Object::Dict(entries));
                changed = true;
            }
        }
        // Property lists can spell the text out (`/ActualText`); the operators naming them go too.
        if text {
            changed |= res.remove(b"Properties").is_some();
        }
        Ok(changed)
    }

    /// A copy of the pattern or form `r` without the text it should lose, if it has any.
    fn stream(&mut self, r: ObjRef, text: bool) -> Result<Option<ObjRef>, CosError> {
        if let Some(done) = self.done.get(&(r, text)) {
            return Ok(*done);
        }
        let object = self.doc.get(r);
        let Object::Stream(s) = &*object else { return Ok(None) };
        let subtype = s.dict.name(b"Subtype");
        if subtype.is_some_and(|t| t != b"Form") {
            return Ok(None);
        }
        // A resource dictionary may list the stream it belongs to: that entry gets the copy too.
        if let Some((copy, used)) = self.open.get_mut(&(r, text)) {
            *used = true;
            return Ok(Some(*copy));
        }
        if self.open.len() >= MAX_DEPTH {
            return Err(refused("they nest too deeply"));
        }
        let reserved = self.doc.add(Object::Null);
        self.open.insert((r, text), (reserved, false));
        let mut dict = s.dict.clone();
        let mut resources = self.entries(&dict, b"Resources");
        let new_resources = self.resources(&mut resources, text)?;
        let mut data = None;
        if text {
            let parsed = pdfcraft_content::parse(&s.decoded()?);
            if parsed.skipped > 0 || parsed.ambiguous_images > 0 {
                return Err(refused("its content can't be read"));
            }
            let mut stripped = false;
            let mut ops = Vec::with_capacity(parsed.ops.len());
            for op in parsed.ops {
                match op.op.as_slice() {
                    b"Tj" | b"TJ" | b"'" | b"\"" | b"DP" => stripped = true,
                    b"BDC" => {
                        stripped = true;
                        ops.push(Op::new("BMC", op.operands.into_iter().take(1).collect()));
                    }
                    _ => ops.push(op),
                }
            }
            if stripped {
                data = Some(serialize_ops(&ops));
            }
        }
        let used = self.open.remove(&(r, text)).is_some_and(|(_, used)| used);
        // A number left null is unreachable, so the save drops it.
        let copy = if data.is_none() && !new_resources && !used {
            None
        } else {
            if new_resources {
                dict.set(b"Resources".to_vec(), Object::Dict(resources));
            }
            let stream = match data {
                Some(data) => {
                    for key in [&b"Length"[..], b"Filter", b"DecodeParms", b"Metadata", b"PieceInfo", b"PCAdded"] {
                        dict.remove(key);
                    }
                    Stream::flate(dict, &data)
                }
                None => Stream { dict, raw: s.raw.clone() },
            };
            self.doc.set(reserved, Object::Stream(stream));
            Some(reserved)
        };
        self.done.insert((r, text), copy);
        Ok(copy)
    }
}
