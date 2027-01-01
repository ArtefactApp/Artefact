//! What the QR tools write: a one page PDF with the code at a size in
//! millimetres, contact sheets of many codes, a ZIP of PNG pictures, and the
//! batch's CSV rows. Plain bytes, no libraries: PNG data goes into the PDF as
//! it is (the PNG's own zlib stream with its row predictors).

use super::art::Art;

/// A4, in points.
pub const A4: (f32, f32) = (595.0, 842.0);
/// Contact sheet: 3 columns by 4 rows, 12 a page (the Kotlin layout).
pub const PER_SHEET: usize = 12;
const MM: f32 = 72.0 / 25.4;

/// Points in `mm` millimetres.
pub fn points(mm: f32) -> f32 {
    mm * MM
}

/// Where code `i` of a contact sheet goes: left, top, width, height in points.
pub fn sheet_slot(i: usize, art: &Art) -> [f32; 4] {
    let x = 32.0 + (i % 3) as f32 * 181.0;
    let y = 30.0 + (i / 3) as f32 * 192.0;
    [x, y, 154.0, 154.0 * art.h as f32 / art.w as f32]
}

/// Where a lone code at `width_pt` goes on its page.
pub fn print_slot(art: &Art, width_pt: f32) -> [f32; 4] {
    [24.0, 24.0, width_pt, width_pt * art.h as f32 / art.w as f32]
}

/// A PDF of A4 pages; each page lists its pictures and where they go
/// (left, top, width, height in points from the page's top left).
pub fn pdf(pages: &[Vec<(&Art, [f32; 4])>]) -> Option<Vec<u8>> {
    let mut objects: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
    let mut page_ids = Vec::new();
    for page in pages {
        let mut names = String::new();
        let mut content = String::new();
        for (i, (art, [x, y, w, h])) in page.iter().enumerate() {
            let (idat, _) = png_stream(art)?;
            let mut o = format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 \
                 /BitsPerComponent 8 /Columns {} >> /Length {} >>\nstream\n",
                art.w,
                art.h,
                art.w,
                idat.len()
            )
            .into_bytes();
            o.extend_from_slice(&idat);
            o.extend_from_slice(b"\nendstream");
            objects.push(o);
            let id = objects.len();
            names.push_str(&format!("/Im{i} {id} 0 R "));
            content.push_str(&format!("q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /Im{i} Do Q\n", A4.1 - y - h));
        }
        let mut c = format!("<< /Length {} >>\nstream\n{content}endstream", content.len()).into_bytes();
        c.shrink_to_fit();
        objects.push(c);
        let cid = objects.len();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /XObject << {names}>> >> /Contents {cid} 0 R >>",
                A4.0, A4.1
            )
            .into_bytes(),
        );
        page_ids.push(objects.len());
    }
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    let kids: String = page_ids.iter().map(|i| format!("{i} 0 R ")).collect();
    objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", page_ids.len()).into_bytes();
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes(),
    );
    Some(out)
}

/// The concatenated IDAT data of the picture's PNG.
fn png_stream(art: &Art) -> Option<(Vec<u8>, usize)> {
    let png = art.png()?;
    let mut data = Vec::new();
    let mut at = 8;
    while at + 8 <= png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        if &png[at + 4..at + 8] == b"IDAT" {
            data.extend_from_slice(png.get(at + 8..at + 8 + len)?);
        }
        at += 12 + len;
    }
    Some((data, art.w))
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for b in data {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// A ZIP of files stored as they are (PNG is compressed already).
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let crc = crc32(data);
        let at = out.len() as u32;
        let head = |v: &mut Vec<u8>, central: bool| {
            if central {
                v.extend_from_slice(&[0x50, 0x4B, 1, 2, 20, 0]);
            } else {
                v.extend_from_slice(&[0x50, 0x4B, 3, 4]);
            }
            v.extend_from_slice(&[20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]); // flags: UTF-8 names; stored; 1980-01-01
            v.extend_from_slice(&crc.to_le_bytes());
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(data.len() as u32).to_le_bytes());
            v.extend_from_slice(&(name.len() as u16).to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            if central {
                v.extend_from_slice(&[0; 8]);
                v.extend_from_slice(&at.to_le_bytes());
            }
            v.extend_from_slice(name.as_bytes());
        };
        head(&mut out, false);
        out.extend_from_slice(data);
        head(&mut central, true);
    }
    let start = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4B, 5, 6, 0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

/// A name that is safe in a file: letters, digits, space, `_` and `-`.
pub fn safe_name(label: &str) -> String {
    label
        .chars()
        .map(|c| if c.is_alphanumeric() || " _-".contains(c) { c } else { '_' })
        .take(60)
        .collect()
}

/// One row of a batch: its label and the link the code holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub url: String,
}

/// The most rows and bytes a batch takes.
pub const MAX_ROWS: usize = 300;
pub const MAX_BYTES: usize = 1 << 20;

/// Reads a `label,url` CSV (a header row, quoted fields, up to 300 rows and
/// 1 MB): the rows, or what is wrong. The Kotlin parser, rule for rule.
pub fn csv_rows(input: &str) -> Result<Vec<Row>, &'static str> {
    const BAD: &str = "The CSV has to be label,url rows with a header, up to 300.";
    if input.len() > MAX_BYTES {
        return Err("That file is over 1 MB.");
    }
    let csv = input.strip_prefix('\u{FEFF}').unwrap_or(input).replace("\r\n", "\n").replace('\r', "\n");
    let mut rows: Vec<Vec<String>> = Vec::new();
    let (mut row, mut field): (Vec<String>, String) = (Vec::new(), String::new());
    let (mut quoted, mut closed) = (false, false);
    let chars: Vec<char> = csv.chars().collect();
    let mut i = 0;
    let mut finish_row = |row: &mut Vec<String>, field: &mut String, closed: &mut bool| -> Result<(), &'static str> {
        row.push(std::mem::take(field));
        *closed = false;
        if row.iter().any(|f| !f.trim().is_empty()) {
            if row.len() != 2 || rows.len() >= MAX_ROWS + 1 {
                return Err(BAD);
            }
            rows.push(std::mem::take(row));
        }
        row.clear();
        Ok(())
    };
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if quoted && c == '"' {
            if chars.get(i) == Some(&'"') {
                field.push('"');
                i += 1;
            } else {
                quoted = false;
                closed = true;
            }
        } else if quoted {
            field.push(c);
        } else if c == ',' {
            if !row.is_empty() {
                return Err(BAD);
            }
            row.push(std::mem::take(&mut field));
            closed = false;
        } else if c == '\n' {
            finish_row(&mut row, &mut field, &mut closed)?;
        } else if closed {
            if c != ' ' && c != '\t' {
                return Err(BAD);
            }
        } else if c == '"' {
            if !field.is_empty() {
                return Err(BAD);
            }
            quoted = true;
        } else {
            field.push(c);
        }
    }
    if quoted {
        return Err(BAD);
    }
    finish_row(&mut row, &mut field, &mut closed)?;
    let header_ok = rows.first().is_some_and(|h| h[0].trim().eq_ignore_ascii_case("label") && h[1].trim().eq_ignore_ascii_case("url"));
    if rows.len() < 2 || !header_ok {
        return Err(BAD);
    }
    rows.into_iter()
        .skip(1)
        .map(|r| {
            if r[0].trim().is_empty() || r[0].chars().count() > 100 {
                return Err("Every row needs a label of up to 100 characters.");
            }
            let url = super::payload::Make::Link
                .encode(&[r[1].clone()], "")
                .map_err(|_| "Every url has to be an http or https link.")?;
            Ok(Row { label: r[0].clone(), url })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::qr::art::{Style, artwork};

    #[test]
    fn csv_follows_the_kotlin_rules() {
        let rows = csv_rows("\u{FEFF}Label,URL\r\n\"Desk, one\",https://a.example/x\n\nTwo,\"https://b.example/\"\n").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label, "Desk, one");
        assert!(csv_rows("label,url\n").is_err());
        assert!(csv_rows("name,url\na,https://x.io\n").is_err());
        assert!(csv_rows("label,url\na,ftp://x.io\n").is_err());
        assert!(csv_rows("label,url\na,b,https://x.io\n").is_err());
        assert!(csv_rows("label,url\n\"a,https://x.io\n").is_err());
        let many = format!("label,url\n{}", "a,https://x.io\n".repeat(301));
        assert!(csv_rows(&many).is_err());
        let ok = format!("label,url\n{}", "a,https://x.io\n".repeat(300));
        assert_eq!(csv_rows(&ok).unwrap().len(), 300);
    }

    #[test]
    fn zip_and_pdf_are_well_formed() {
        let art = artwork("https://x.io", &Style::default(), 256).unwrap();
        let png = art.png().unwrap();
        let z = zip(&[("1-a.png".into(), png.clone()), ("2-b.png".into(), png)]);
        assert_eq!(&z[..4], b"PK\x03\x04");
        assert_eq!(&z[z.len() - 22..z.len() - 18], b"PK\x05\x06");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let p = pdf(&[vec![(&art, sheet_slot(0, &art))], vec![(&art, print_slot(&art, 113.0))]]).unwrap();
        let text = String::from_utf8_lossy(&p);
        assert!(text.starts_with("%PDF-1.4") && text.contains("/Count 2") && text.trim_end().ends_with("%%EOF"));
    }
}
