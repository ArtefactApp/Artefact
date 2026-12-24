//! Export library: a ZIP of the notes, folders and the pictures they use.
//! Locked notes and their pictures are left out, as are settings and linked
//! documents (Kotlin `LibraryExport.kt`). Entries are stored, not compressed.

use std::path::PathBuf;

use crate::mock::Data;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (!(crc & 1)).wrapping_add(1));
        }
    }
    !crc
}

struct Zip {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl Zip {
    fn add(&mut self, name: &str, bytes: &[u8]) {
        let crc = crc32(bytes);
        let at = self.out.len() as u32;
        let n = name.as_bytes();
        let head = |v: &mut Vec<u8>, central: bool| {
            if central {
                v.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
                v.extend_from_slice(&20u16.to_le_bytes()); // made by
            } else {
                v.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            }
            v.extend_from_slice(&20u16.to_le_bytes()); // needs
            v.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
            v.extend_from_slice(&0u16.to_le_bytes()); // stored
            v.extend_from_slice(&0u16.to_le_bytes()); // time
            v.extend_from_slice(&0x0021u16.to_le_bytes()); // date
            v.extend_from_slice(&crc.to_le_bytes());
            v.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            v.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            v.extend_from_slice(&(n.len() as u16).to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central {
                v.extend_from_slice(&[0u8; 10]); // comment, disk, internal
                v.extend_from_slice(&0u32.to_le_bytes()); // external
                v.extend_from_slice(&at.to_le_bytes());
            }
            v.extend_from_slice(n);
        };
        head(&mut self.out, false);
        self.out.extend_from_slice(bytes);
        head(&mut self.central, true);
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let start = self.out.len() as u32;
        let size = self.central.len() as u32;
        self.out.extend_from_slice(&self.central);
        self.out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&[0u8; 4]);
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&size.to_le_bytes());
        self.out.extend_from_slice(&start.to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes());
        self.out
    }
}

/// The library as ZIP bytes: notes.json, folders.json and media/.
pub fn library_bytes(data: &Data) -> Vec<u8> {
    let notes: Vec<_> = data.notes.iter().filter(|n| !n.locked).collect();
    let mut folders = data.folders.clone();
    for f in &mut folders {
        f.files.clear();
    }
    let mut zip = Zip { out: Vec::new(), central: Vec::new(), count: 0 };
    zip.add("notes.json", serde_json::to_string_pretty(&notes).unwrap_or_default().as_bytes());
    zip.add("folders.json", serde_json::to_string_pretty(&folders).unwrap_or_default().as_bytes());
    let mut ids: Vec<_> = notes.iter().flat_map(|n| n.pictures.iter().copied()).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let Some(path) = crate::store::photo_path(data, id) else { continue };
        if let (Ok(bytes), Some(name)) = (std::fs::read(&path), data.photo_files.get(&id)) {
            zip.add(&format!("media/{name}"), &bytes);
        }
    }
    zip.finish()
}

/// Writes the ZIP into the app's files and returns it; none when there is nowhere to write.
pub fn write(data: &Data) -> Option<PathBuf> {
    let dir = data.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("export");
    std::fs::create_dir_all(&dir).ok()?;
    let to = dir.join("Artefact-library.zip");
    std::fs::write(&to, library_bytes(data)).ok()?;
    Some(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_check_string() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn zip_has_entries_and_ends_with_directory() {
        let mut z = Zip { out: Vec::new(), central: Vec::new(), count: 0 };
        z.add("a.txt", b"hello");
        let bytes = z.finish();
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert_eq!(&bytes[bytes.len() - 22..bytes.len() - 18], b"PK\x05\x06");
    }
}
