//! Writes a picture as a PNG file. zlib does the compression and checksums;
//! the file format around them is written here.

use crate::canvas::Canvas;
use std::ffi::{c_int, c_uint, c_ulong};

#[link(name = "z")]
unsafe extern "C" {
    fn compressBound(source_len: c_ulong) -> c_ulong;
    fn compress2(dest: *mut u8, dest_len: *mut c_ulong, source: *const u8, source_len: c_ulong, level: c_int) -> c_int;
    fn crc32(crc: c_ulong, buf: *const u8, len: c_uint) -> c_ulong;
    #[cfg(test)]
    fn uncompress(dest: *mut u8, dest_len: *mut c_ulong, source: *const u8, source_len: c_ulong) -> c_int;
}

fn deflate(data: &[u8]) -> Vec<u8> {
    // SAFETY: `out` has room for `compressBound` bytes, the most zlib writes,
    // and `len` tells zlib that size and receives the size used.
    unsafe {
        let mut len = compressBound(data.len() as c_ulong);
        let mut out = vec![0u8; len as usize];
        let status = compress2(out.as_mut_ptr(), &mut len, data.as_ptr(), data.len() as c_ulong, 6);
        assert_eq!(status, 0, "zlib compress2 failed");
        out.truncate(len as usize);
        out
    }
}

fn checksum(parts: &[&[u8]]) -> u32 {
    let mut crc: c_ulong = 0;
    for part in parts {
        for piece in part.chunks(1 << 30) {
            // SAFETY: `piece` is a valid slice of the given length.
            crc = unsafe { crc32(crc, piece.as_ptr(), piece.len() as c_uint) };
        }
    }
    crc as u32
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&checksum(&[kind, data]).to_be_bytes());
}

/// The bytes of an 8-bit RGB PNG of the canvas.
pub fn encode(canvas: &Canvas) -> Vec<u8> {
    let (w, h) = (canvas.w, canvas.h);
    let mut raw = Vec::with_capacity(h * (1 + 3 * w));
    for row in canvas.px.chunks(w.max(1)).take(h) {
        raw.push(0); // filter type: none
        for &p in row {
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut header = Vec::new();
    header.extend_from_slice(&(w as u32).to_be_bytes());
    header.extend_from_slice(&(h as u32).to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB, deflate, no filter set, no interlace

    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &deflate(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

pub fn write(path: &str, canvas: &Canvas) -> std::io::Result<()> {
    std::fs::write(path, encode(canvas))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Splits a PNG into (kind, data) chunks, checking every checksum.
    fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let mut at = 8;
        let mut out = Vec::new();
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let kind = &png[at + 4..at + 8];
            let data = &png[at + 8..at + 8 + len];
            let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc, checksum(&[kind, data]), "checksum of {kind:?}");
            out.push((String::from_utf8(kind.to_vec()).unwrap(), data.to_vec()));
            at += 12 + len;
        }
        out
    }

    #[test]
    fn checksum_matches_the_png_standard() {
        // The CRC of an empty IEND chunk is the well known AE 42 60 82.
        assert_eq!(checksum(&[b"IEND"]), 0xae42_6082);
        assert_eq!(checksum(&[b"IE", b"ND"]), 0xae42_6082);
    }

    #[test]
    fn picture_survives_a_round_trip() {
        let mut canvas = Canvas::new(7, 3);
        for (i, p) in canvas.px.iter_mut().enumerate() {
            *p = (i as u32 * 0x0b_1d_35) & 0xff_ff_ff;
        }
        let parts = chunks(&encode(&canvas));
        let kinds: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        assert_eq!(parts[0].1, [0, 0, 0, 7, 0, 0, 0, 3, 8, 2, 0, 0, 0]);
        assert!(parts[2].1.is_empty());

        let mut raw = vec![0u8; 3 * (1 + 3 * 7)];
        let mut len = raw.len() as c_ulong;
        // SAFETY: `raw` is `len` bytes long and the source slice is valid.
        let status = unsafe {
            uncompress(raw.as_mut_ptr(), &mut len, parts[1].1.as_ptr(), parts[1].1.len() as c_ulong)
        };
        assert_eq!((status, len as usize), (0, raw.len()));
        for y in 0..3 {
            let row = &raw[y * 22..(y + 1) * 22];
            assert_eq!(row[0], 0);
            for x in 0..7 {
                let p = canvas.px[y * 7 + x];
                assert_eq!(row[1 + 3 * x..4 + 3 * x], [(p >> 16) as u8, (p >> 8) as u8, p as u8]);
            }
        }
    }
}
