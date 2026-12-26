use std::collections::HashSet;

use pdfcraft_cos::{Dict, Document, ObjRef, Object, PdfString};

fn root(doc: &Document) -> Result<(ObjRef, Dict), String> {
    let root = doc.root().ok_or_else(|| "the document has no catalog".to_string())?;
    let dict = doc.get(root).as_dict().cloned().ok_or_else(|| "the document catalog is invalid".to_string())?;
    Ok((root, dict))
}

fn checked_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("a layer name can't be empty".into());
    }
    if name.len() > 1024 {
        return Err("a layer name can't exceed 1024 UTF-8 bytes".into());
    }
    Ok(())
}

fn read_dict(doc: &Document, obj: &Object, label: &str) -> Result<Dict, String> {
    doc.resolve(obj).as_dict().cloned().ok_or_else(|| format!("the PDF {label} dictionary is invalid"))
}

fn read_array(doc: &Document, obj: &Object, label: &str) -> Result<Vec<Object>, String> {
    doc.resolve(obj).as_array().cloned().ok_or_else(|| format!("the PDF {label} array is invalid"))
}

fn write_child(doc: &mut Document, parent: &mut Dict, key: &[u8], value: Object) {
    if let Some(reference) = parent.get(key).and_then(Object::as_ref) {
        doc.set(reference, value);
    } else {
        parent.set(key.to_vec(), value);
    }
}

fn read_properties(doc: &Document, catalog: &Dict) -> Result<(Option<ObjRef>, Dict), String> {
    match catalog.get(b"OCProperties") {
        Some(Object::Ref(reference)) => Ok((Some(*reference), read_dict(doc, &Object::Ref(*reference), "optional-content properties")?)),
        Some(value) => Ok((None, read_dict(doc, value, "optional-content properties")?)),
        None => Ok((None, Dict::new())),
    }
}

fn write_properties(doc: &mut Document, root_ref: ObjRef, mut catalog: Dict, properties_ref: Option<ObjRef>, properties: Dict) {
    if let Some(reference) = properties_ref {
        doc.set(reference, Object::Dict(properties));
        catalog.set(b"OCProperties".to_vec(), Object::Ref(reference));
    } else {
        catalog.set(b"OCProperties".to_vec(), Object::Dict(properties));
    }
    doc.set(root_ref, Object::Dict(catalog));
}

fn registered_groups(doc: &Document, properties: &Dict) -> Result<Vec<Object>, String> {
    match properties.get(b"OCGs") {
        Some(value) => read_array(doc, value, "OCGs"),
        None => Ok(Vec::new()),
    }
}

fn has_group(groups: &[Object], id: ObjRef) -> bool {
    groups.iter().any(|group| group.as_ref() == Some(id))
}

fn set_array_key(doc: &mut Document, dict: &mut Dict, key: &[u8], values: Vec<Object>) {
    write_child(doc, dict, key, Object::Array(values));
}

fn ensure_group(doc: &Document, properties: &Dict, id: ObjRef) -> Result<(), String> {
    let groups = registered_groups(doc, properties)?;
    if has_group(&groups, id) && doc.get(id).as_dict().is_some_and(|d| d.name(b"Type") == Some(b"OCG")) {
        Ok(())
    } else {
        Err("the selected optional-content group no longer exists".into())
    }
}

fn update_default_config(
    doc: &mut Document,
    properties: &mut Dict,
    f: impl FnOnce(&mut Document, &mut Dict) -> Result<(), String>,
) -> Result<(), String> {
    let mut config = match properties.get(b"D") {
        Some(value) => read_dict(doc, value, "default optional-content configuration")?,
        None => Dict::new(),
    };
    f(doc, &mut config)?;
    write_child(doc, properties, b"D", Object::Dict(config));
    Ok(())
}

pub(crate) fn create(doc: &mut Document, name: &str) -> Result<(), String> {
    checked_name(name)?;
    let (root_ref, catalog) = root(doc)?;
    let (properties_ref, mut properties) = read_properties(doc, &catalog)?;
    let mut groups = registered_groups(doc, &properties)?;
    let mut group = Dict::new();
    group.set(b"Type".to_vec(), Object::name("OCG"));
    group.set(b"Name".to_vec(), PdfString::text(name));
    let id = doc.add(Object::Dict(group));
    groups.push(Object::Ref(id));
    set_array_key(doc, &mut properties, b"OCGs", groups);

    update_default_config(doc, &mut properties, |doc, config| {
        let order = match config.get(b"Order") {
            Some(value) => read_array(doc, value, "default layer order")?,
            None => Vec::new(),
        };
        let mut order = order;
        order.push(Object::Ref(id));
        set_array_key(doc, config, b"Order", order);

        let base_off = config.get(b"BaseState").and_then(|v| doc.resolve(v).as_name().map(|n| n == b"OFF")).unwrap_or(false);
        if base_off {
            let mut on = match config.get(b"ON") {
                Some(value) => read_array(doc, value, "default ON")?,
                None => Vec::new(),
            };
            if !has_group(&on, id) {
                on.push(Object::Ref(id));
            }
            set_array_key(doc, config, b"ON", on);
        }
        Ok(())
    })?;
    write_properties(doc, root_ref, catalog, properties_ref, properties);
    Ok(())
}

pub(crate) fn rename(doc: &mut Document, id: ObjRef, name: &str) -> Result<(), String> {
    checked_name(name)?;
    let (root_ref, catalog) = root(doc)?;
    let (properties_ref, properties) = read_properties(doc, &catalog)?;
    ensure_group(doc, &properties, id)?;
    doc.update_dict(id, |d| d.set(b"Name".to_vec(), PdfString::text(name))).map_err(|e| e.to_string())?;
    write_properties(doc, root_ref, catalog, properties_ref, properties);
    Ok(())
}

fn filter_ref_array(doc: &Document, value: &Object, id: ObjRef, label: &str) -> Result<Vec<Object>, String> {
    Ok(read_array(doc, value, label)?.into_iter().filter(|o| o.as_ref() != Some(id)).collect())
}

fn remove_from_order(doc: &mut Document, value: &Object, id: ObjRef, seen: &mut HashSet<ObjRef>, depth: usize) -> Result<Object, String> {
    if depth > 64 {
        return Err("the optional-content order is nested too deeply".into());
    }
    match value {
        Object::Ref(reference) if doc.get(*reference).as_array().is_some() => {
            if !seen.insert(*reference) {
                return Ok(value.clone());
            }
            let mut array = read_array(doc, value, "layer order")?;
            let mut changed = false;
            for item in &mut array {
                if item.as_ref() == Some(id) {
                    changed = true;
                    *item = Object::Null;
                } else if matches!(item, Object::Array(_) | Object::Ref(_)) {
                    let next = remove_from_order(doc, item, id, seen, depth + 1)?;
                    changed |= next != *item;
                    *item = next;
                }
            }
            array.retain(|o| !matches!(o, Object::Null));
            if changed {
                doc.set(*reference, Object::Array(array));
            }
            Ok(value.clone())
        }
        Object::Array(values) => {
            let mut out = Vec::with_capacity(values.len());
            for item in values {
                if item.as_ref() == Some(id) {
                    continue;
                }
                let next =
                    if matches!(item, Object::Array(_) | Object::Ref(_)) { remove_from_order(doc, item, id, seen, depth + 1)? } else { item.clone() };
                out.push(next);
            }
            Ok(Object::Array(out))
        }
        _ => Ok(value.clone()),
    }
}

fn clean_radio_groups(doc: &mut Document, config: &mut Dict, id: ObjRef) -> Result<(), String> {
    let Some(value) = config.get(b"RBGroups").cloned() else { return Ok(()) };
    let groups = read_array(doc, &value, "radio-button groups")?;
    let mut cleaned = Vec::new();
    for group in groups {
        let members = read_array(doc, &group, "radio-button group")?;
        let members: Vec<_> = members.into_iter().filter(|member| member.as_ref() != Some(id)).collect();
        if members.len() > 1 {
            if let Some(reference) = group.as_ref() {
                doc.set(reference, Object::Array(members));
                cleaned.push(group);
            } else {
                cleaned.push(Object::Array(members));
            }
        }
    }
    set_array_key(doc, config, b"RBGroups", cleaned);
    Ok(())
}

fn clean_application(doc: &mut Document, action: &mut Dict, id: ObjRef) -> Result<bool, String> {
    let Some(groups) = action.get(b"OCGs").cloned() else { return Ok(false) };
    let filtered = filter_ref_array(doc, &groups, id, "automatic state OCGs")?;
    if let Some(reference) = groups.as_ref() {
        doc.set(reference, Object::Array(filtered));
    } else {
        action.set(b"OCGs".to_vec(), Object::Array(filtered));
    }
    Ok(true)
}

fn clean_applications(doc: &mut Document, dict: &mut Dict, id: ObjRef) -> Result<(), String> {
    let Some(value) = dict.get(b"AS").cloned() else { return Ok(()) };
    let mut actions = read_array(doc, &value, "automatic state changes")?;
    let mut changed = false;
    for action in &mut actions {
        match action {
            Object::Ref(reference) => {
                let mut action_dict = doc.get(*reference).as_dict().cloned().unwrap_or_default();
                if clean_application(doc, &mut action_dict, id)? {
                    doc.set(*reference, Object::Dict(action_dict));
                    changed = true;
                }
            }
            Object::Dict(action_dict) => changed |= clean_application(doc, action_dict, id)?,
            _ => {}
        }
    }
    if changed {
        set_array_key(doc, dict, b"AS", actions);
    }
    Ok(())
}

fn clean_config(doc: &mut Document, config: &mut Dict, id: ObjRef) -> Result<(), String> {
    for key in [b"ON".as_slice(), b"OFF", b"Locked"] {
        if let Some(value) = config.get(key).cloned() {
            let filtered = filter_ref_array(doc, &value, id, "configuration OCG list")?;
            set_array_key(doc, config, key, filtered);
        }
    }
    clean_radio_groups(doc, config, id)?;
    if let Some(value) = config.get(b"Order").cloned() {
        let order = remove_from_order(doc, &value, id, &mut HashSet::new(), 0)?;
        if !matches!(value, Object::Ref(_)) {
            write_child(doc, config, b"Order", order);
        }
    }
    clean_applications(doc, config, id)?;
    Ok(())
}

fn remove_annotation_layer_refs(doc: &mut Document, id: ObjRef) -> Result<(), String> {
    for page in pdfcraft_annot::page_refs(doc).map_err(|e| e.to_string())? {
        let page_dict = doc.get(page).as_dict().cloned().unwrap_or_default();
        let Some(annots_obj) = page_dict.get(b"Annots").cloned() else { continue };
        let mut annots = read_array(doc, &annots_obj, "page annotations")?;
        let mut changed_array = false;
        for item in &mut annots {
            match item {
                Object::Ref(reference) => {
                    let annot = doc.get(*reference);
                    if annot.as_dict().and_then(|d| d.get(b"OC")).and_then(Object::as_ref) == Some(id) {
                        doc.update_dict(*reference, |d| {
                            d.remove(b"OC");
                        })
                        .map_err(|e| e.to_string())?;
                    }
                }
                Object::Dict(dict) if dict.get(b"OC").and_then(Object::as_ref) == Some(id) => {
                    let mut dict = dict.clone();
                    dict.remove(b"OC");
                    *item = Object::Dict(dict);
                    changed_array = true;
                }
                _ => {}
            }
        }
        if changed_array {
            if let Some(reference) = annots_obj.as_ref() {
                doc.set(reference, Object::Array(annots));
            } else {
                doc.update_dict(page, |d| d.set(b"Annots".to_vec(), Object::Array(annots))).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

pub(crate) fn delete(doc: &mut Document, id: ObjRef) -> Result<(), String> {
    let (root_ref, catalog) = root(doc)?;
    let (properties_ref, mut properties) = read_properties(doc, &catalog)?;
    let mut groups = registered_groups(doc, &properties)?;
    ensure_group(doc, &properties, id)?;
    groups.retain(|group| group.as_ref() != Some(id));
    set_array_key(doc, &mut properties, b"OCGs", groups);

    update_default_config(doc, &mut properties, |doc, config| clean_config(doc, config, id))?;
    if let Some(configs) = properties.get(b"Configs").cloned() {
        let mut configs = read_array(doc, &configs, "optional-content configurations")?;
        for item in &mut configs {
            match item {
                Object::Ref(reference) => {
                    let reference = *reference;
                    let mut config = read_dict(doc, &Object::Ref(reference), "optional-content configuration")?;
                    clean_config(doc, &mut config, id)?;
                    doc.set(reference, Object::Dict(config));
                }
                Object::Dict(config) => clean_config(doc, config, id)?,
                _ => {}
            }
        }
        set_array_key(doc, &mut properties, b"Configs", configs);
    }
    remove_annotation_layer_refs(doc, id)?;
    write_properties(doc, root_ref, catalog, properties_ref, properties);
    Ok(())
}

pub(crate) fn set_annotation_layer(doc: &mut Document, page: usize, index: usize, layer: Option<ObjRef>) -> Result<(), String> {
    if let Some(id) = layer {
        let (_, catalog) = root(doc)?;
        let (_, properties) = read_properties(doc, &catalog)?;
        ensure_group(doc, &properties, id)?;
    }
    let pages = pdfcraft_annot::page_refs(doc).map_err(|e| e.to_string())?;
    let page_ref = *pages.get(page).ok_or_else(|| format!("page {} does not exist", page.saturating_add(1)))?;
    let page_dict = doc.get(page_ref).as_dict().cloned().ok_or_else(|| "the page dictionary is invalid".to_string())?;
    let annots_obj = page_dict.get(b"Annots").cloned().ok_or_else(|| format!("there is no annotation {index} on page {page}"))?;
    let mut annots = read_array(doc, &annots_obj, "page annotations")?;
    let entry = annots.get(index).cloned().ok_or_else(|| format!("there is no annotation {index} on page {page}"))?;
    let reference = match entry {
        Object::Ref(reference) => reference,
        Object::Dict(dict) => {
            let reference = doc.add(Object::Dict(dict));
            if let Some(array_ref) = annots_obj.as_ref() {
                annots[index] = Object::Ref(reference);
                doc.set(array_ref, Object::Array(annots));
            } else {
                annots[index] = Object::Ref(reference);
                doc.update_dict(page_ref, |d| d.set(b"Annots".to_vec(), Object::Array(annots))).map_err(|e| e.to_string())?;
            }
            reference
        }
        _ => return Err(format!("there is no editable annotation {index} on page {page}")),
    };
    let dict = doc.get(reference).as_dict().cloned().ok_or_else(|| "the selected annotation is invalid".to_string())?;
    let subtype = dict.name(b"Subtype").map(String::from_utf8_lossy).map(|s| s.into_owned()).unwrap_or_default();
    if !pdfcraft_annot::is_comment_subtype(&subtype) {
        return Err("optional-content layers can only be assigned to editable comments".into());
    }
    if pdfcraft_annot::summaries(doc).iter().any(|a| a.page == page && a.index == index && a.locked) {
        return Err("the selected annotation is locked".into());
    }
    doc.update_dict(reference, |d| match layer {
        Some(id) => d.set(b"OC".to_vec(), Object::Ref(id)),
        None => {
            d.remove(b"OC");
        }
    })
    .map_err(|e| e.to_string())
}
