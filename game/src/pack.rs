//! Packs saved worlds. Cells lie on the card one behind the other, but the same number of all cells packs far
//! better than all numbers of one cell. So rows are turned into columns first, and empty rows are left out.
use std::io::{self, Read, Write};

/// Fast enough to save beside the game. Higher levels take many times longer for a few percent.
const LEVEL: i32 = 3;
/// How far back repetitions are found: 2^27 bytes.
const WINDOW: u32 = 27;
/// Rows that are turned into columns together.
const ROWS: usize = 1 << 16;

fn bad(e: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

/// Turns rows of 32-bit numbers into columns: the lowest bytes of the first number of all rows, then the next bytes.
fn turn(rows: &[u8], wide: usize, out: &mut Vec<u8>) {
    let n = rows.len() / wide;
    out.resize(rows.len(), 0);
    for (r, row) in rows.chunks_exact(wide).enumerate() {
        for (c, b) in row.iter().enumerate() {
            out[c * n + r] = *b;
        }
    }
}
fn turn_back(columns: &[u8], wide: usize, out: &mut [u8]) {
    let n = columns.len() / wide;
    for (r, row) in out.chunks_exact_mut(wide).enumerate() {
        for (c, b) in row.iter_mut().enumerate() {
            *b = columns[c * n + r];
        }
    }
}

/// Writes one part: the bytes of a row, the size, the packed size, then what is packed. Rows of 0 bytes mean
/// that the part has none.
pub fn write(to: &mut impl Write, part: &[u8], wide: usize) -> io::Result<()> {
    let wide = if wide > 1 && part.len() % wide == 0 { wide } else { 0 };
    let mut z = zstd::Encoder::new(Vec::new(), LEVEL)?;
    z.window_log(WINDOW)?;
    z.long_distance_matching(true)?;
    z.include_checksum(true)?;
    if wide == 0 {
        z.write_all(part)?;
    } else {
        // One bit for each row that isn't empty, then those rows.
        let full: Vec<&[u8]> = part.chunks_exact(wide).filter(|r| r.iter().any(|b| *b != 0)).collect();
        let bits: Vec<u8> = part.chunks(wide * 8).map(|e| e.chunks_exact(wide).enumerate().map(|(n, r)| (r.iter().any(|b| *b != 0) as u8) << n).sum()).collect();
        z.write_all(&bits)?;
        let mut columns = Vec::new();
        for some in full.chunks(ROWS) {
            turn(&some.concat(), wide, &mut columns);
            z.write_all(&columns)?;
        }
    }
    let packed = z.finish()?;
    to.write_all(&(wide as u32).to_le_bytes())?;
    to.write_all(&(part.len() as u64).to_le_bytes())?;
    to.write_all(&(packed.len() as u64).to_le_bytes())?;
    to.write_all(&packed)
}

/// Reads one part and puts it behind `out`, which may grow to `most` bytes. Sizes come from the file, so they
/// are not trusted with memory.
pub fn read(from: &mut impl Read, out: &mut Vec<u8>, most: u64) -> io::Result<()> {
    let (mut wide, mut size, mut packed) = ([0; 4], [0; 8], [0; 8]);
    from.read_exact(&mut wide)?;
    from.read_exact(&mut size)?;
    from.read_exact(&mut packed)?;
    let (wide, size, packed) = (u32::from_le_bytes(wide) as usize, u64::from_le_bytes(size), u64::from_le_bytes(packed));
    if size > most.saturating_sub(out.len() as u64) || (wide > 0 && size % wide as u64 != 0) {
        return Err(bad("the saved world is damaged"));
    }
    let mut z = zstd::Decoder::new(from.by_ref().take(packed))?;
    z.window_log_max(WINDOW)?;
    let start = out.len();
    if wide == 0 {
        z.by_ref().take(size).read_to_end(out)?;
    } else {
        let rows = size as usize / wide;
        let mut bits = Vec::new();
        z.by_ref().take(rows.div_ceil(8) as u64).read_to_end(&mut bits)?;
        if bits.len() != rows.div_ceil(8) {
            return Err(bad("the saved world is damaged"));
        }
        let full: Vec<usize> = (0..rows).filter(|r| bits[r / 8] >> (r % 8) & 1 == 1).collect();
        out.resize(start + size as usize, 0);
        let mut columns = Vec::new();
        for some in full.chunks(ROWS) {
            columns.resize(some.len() * wide, 0);
            z.read_exact(&mut columns)?;
            let mut back = vec![0; columns.len()];
            turn_back(&columns, wide, &mut back);
            for (r, row) in some.iter().zip(back.chunks_exact(wide)) {
                out[start + r * wide..][..wide].copy_from_slice(row);
            }
        }
    }
    // Reads the checksum too, and finds out if there is more than there should be.
    let more = io::copy(&mut z, &mut io::sink())?;
    if out.len() - start != size as usize || more > 0 {
        return Err(bad("the saved world is damaged"));
    }
    // What is packed may end before its place does.
    io::copy(&mut z.finish().into_inner(), &mut io::sink())?;
    Ok(())
}

/// Short texts, such as the notes about a world.
pub fn text(t: &[u8]) -> io::Result<Vec<u8>> {
    let mut z = zstd::Encoder::new(Vec::new(), LEVEL)?;
    z.long_distance_matching(true)?;
    z.include_checksum(true)?;
    z.write_all(t)?;
    z.finish()
}
/// Undoes `text`, or gives nothing if this is something else or longer than `most`.
pub fn text_back(t: &[u8], most: u64) -> Option<Vec<u8>> {
    if !is_text(t) {
        return None;
    }
    let mut out = Vec::new();
    zstd::Decoder::new(t).ok()?.take(most + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= most).then_some(out)
}
pub fn is_text(t: &[u8]) -> bool {
    t.starts_with(&zstd::zstd_safe::MAGICNUMBER.to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_come_back() {
        // Rows of 12 bytes, two thirds of them empty, and more of them than fit into one block.
        let rows: Vec<u8> = (0..ROWS as u32 * 4 + 5).flat_map(|n| if n % 3 == 0 { [n, n * 7, n ^ 9] } else { [0; 3] }).flat_map(u32::to_le_bytes).collect();
        for (part, wide) in [(&rows[..], 12), (&rows, 0), (&rows, 16), (&rows, 7), (&[], 12), (&[0; 24], 12), (&rows[..13], 13)] {
            let mut file = Vec::new();
            write(&mut file, part, wide).unwrap();
            file.extend(b"next");
            let mut from = &file[..];
            let mut out = b"before".to_vec();
            read(&mut from, &mut out, part.len() as u64 + 6).unwrap();
            assert!(out[..6] == *b"before" && out[6..] == *part && from == b"next", "{} bytes in rows of {wide}", part.len());
            // Too large, cut off or changed is an error, not a crash.
            if !part.is_empty() {
                assert!(read(&mut &file[..], &mut Vec::new(), part.len() as u64 - 1).is_err());
            }
            let end = file.len() - 4;
            assert!(read(&mut &file[..end - 3], &mut Vec::new(), 1 << 30).is_err());
            file[end - 1] ^= 1;
            assert!(read(&mut &file[..], &mut Vec::new(), 1 << 30).is_err());
        }
        assert_eq!(text_back(&text(b"hello").unwrap(), 5).unwrap(), b"hello");
        assert!(text_back(&text(b"hello").unwrap(), 4).is_none() && text_back(b"hello", 9).is_none());
    }
}
