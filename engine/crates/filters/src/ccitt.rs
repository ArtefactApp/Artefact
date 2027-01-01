//! CCITT Group 4 encoding for `CCITTFaxDecode` (ISO 32000-2 §7.4.6), with `/K -1`. The coding is
//! the `fax` crate's; this module checks what it is given.

use fax::encoder::Encoder;
use fax::{Color, VecWriter};

use crate::FilterError as CodecError;

/// The widest row [`encode_g4`] encodes. The encoder counts the positions in a row in 16 bits
/// and adds two of them, so a row stays within half that range.
pub const MAX_G4_COLUMNS: u32 = 32_767;

/// `rows` rows of `columns` 1-bit samples, most significant bit first, each row starting on a new
/// byte (as a PDF image's samples are packed), encoded as CCITT Group 4 with an end-of-block mark.
///
/// A 0 bit is coded black and a 1 bit white, so the stream decodes to the same bits with
/// `/BlackIs1 false`, the default: an image keeps its colour space and decode array. Bytes after
/// the last row are ignored, as are the bits that pad a row to a whole byte.
///
/// Errors: no rows or columns, or rows wider than [`MAX_G4_COLUMNS`] ([`CodecError::Unsupported`]);
/// fewer bytes than the rows need ([`CodecError::Corrupt`]).
pub fn encode_g4(data: &[u8], columns: u32, rows: u32) -> Result<Vec<u8>, CodecError> {
    let width = match u16::try_from(columns) {
        Ok(w) if w > 0 && columns <= MAX_G4_COLUMNS => w,
        _ => return Err(CodecError::Unsupported(format!("CCITT Group 4 encoding of rows {columns} samples wide"))),
    };
    if rows == 0 {
        return Err(CodecError::Unsupported("CCITT Group 4 encoding of an image without rows".into()));
    }
    let stride = usize::from(width).div_ceil(8);
    let samples = usize::try_from(rows).ok().and_then(|r| r.checked_mul(stride)).and_then(|n| data.get(..n)).ok_or_else(|| CodecError::Corrupt {
        filter: "CCITTFaxDecode",
        detail: format!("{} bytes for {rows} rows of {columns} samples", data.len()),
    })?;
    let mut encoder = Encoder::new(VecWriter::new());
    for row in samples.chunks_exact(stride) {
        let pels = (0..usize::from(width)).map(|x| {
            let white = row.get(x / 8).is_some_and(|b| b & (0x80 >> (x % 8)) != 0);
            if white { Color::White } else { Color::Black }
        });
        // `VecWriter` writes to memory: its error type has no values.
        if let Err(never) = encoder.encode_line(pels, width) {
            match never {}
        }
    }
    match encoder.finish() {
        Ok(writer) => Ok(writer.finish()),
        Err(never) => match never {},
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use fax::{Color, decoder};

    /// The rows an independent decoder reads back, as packed samples with a 1 bit for white.
    fn decode(coded: &[u8], columns: u16, rows: usize) -> Vec<Vec<bool>> {
        let mut out: Vec<Vec<bool>> = Vec::new();
        decoder::decode_g4(coded.iter().copied(), columns, Some(rows as u16), |line| {
            out.push(decoder::pels(line, columns).map(|c| c == Color::White).collect());
        })
        .expect("the stream decodes");
        out
    }

    fn unpack(data: &[u8], columns: usize, rows: usize) -> Vec<Vec<bool>> {
        let stride = columns.div_ceil(8);
        (0..rows).map(|y| (0..columns).map(|x| data[y * stride + x / 8] & (0x80 >> (x % 8)) != 0).collect()).collect()
    }

    #[test]
    fn group_4_coding_reads_back_as_the_same_samples() {
        for (columns, rows) in [(8usize, 1usize), (13, 5), (64, 3), (1000, 4), (1, 7)] {
            let stride = columns.div_ceil(8);
            let data: Vec<u8> = (0..stride * rows).map(|i| ((i * 37 + i / 3 * 11) % 251) as u8).collect();
            let coded = encode_g4(&data, columns as u32, rows as u32).unwrap();
            assert_eq!(decode(&coded, columns as u16, rows), unpack(&data, columns, rows), "{columns} × {rows}");
        }
    }

    #[test]
    fn a_blank_page_codes_in_a_few_bytes() {
        let coded = encode_g4(&vec![0xFF; 100 * 200], 800, 200).unwrap();
        assert!(coded.len() < 100, "{} bytes", coded.len());
    }

    #[test]
    fn what_cannot_be_coded_is_refused() {
        assert!(matches!(encode_g4(&[0; 8], 0, 1), Err(CodecError::Unsupported(_))));
        assert!(matches!(encode_g4(&[0; 8], 8, 0), Err(CodecError::Unsupported(_))));
        assert!(matches!(encode_g4(&[], MAX_G4_COLUMNS + 1, 1), Err(CodecError::Unsupported(_))));
        assert!(matches!(encode_g4(&[0; 3], 16, 2), Err(CodecError::Corrupt { .. })), "two rows of 16 need 4 bytes");
    }
}
