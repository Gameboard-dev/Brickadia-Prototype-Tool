//! Reading the members of a zip archive: the runtime's packs come as zips
//! (stable-diffusion.cpp's release, or the release workflow's own).
//!
//! Only what those archives use is read: the central directory at the
//! end, each member's local header, and members stored or deflated
//! (methods 0 and 8), without ZIP64, as no member is near 4 GB (the
//! largest, cuBLASLt, is 675 MB). The deflate stream is flate2's; the
//! directory is read here, as it is a few fixed-layout records and the
//! `zip` crate would bring a dozen crates for them. The archive's own
//! SHA-256 is checked before it is opened, and each member's after it is
//! unpacked, so a damaged or altered archive is refused either way.
//! The format: <https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT>,
//! sections 4.3.7 (local header), 4.3.12 (central directory) and 4.3.16
//! (end of central directory).

use std::io::{Read, Seek, SeekFrom, Write};

/// A member: its name, how it is stored, its sizes and where its local
/// header is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub method: u16,
    pub packed: u64,
    pub size: u64,
    header: u64,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn bad(why: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("not a zip this generator reads: {why}"))
}

/// The members listed in the archive's central directory.
pub fn members<R: Read + Seek>(r: &mut R) -> std::io::Result<Vec<Member>> {
    let len = r.seek(SeekFrom::End(0))?;
    // (the end record is 22 bytes and a comment of at most 65535 after it)
    let tail = len.min(22 + 65535);
    r.seek(SeekFrom::Start(len - tail))?;
    let mut end = vec![0u8; tail as usize];
    r.read_exact(&mut end)?;
    let at = (0..end.len().saturating_sub(21)).rev().find(|&i| u32_at(&end, i) == Some(0x0605_4b50)).ok_or_else(|| bad("no end of central directory"))?;
    let count = u16_at(&end, at + 10).ok_or_else(|| bad("end record"))? as usize;
    let (dir_size, dir_at) = (u32_at(&end, at + 12).ok_or_else(|| bad("end record"))? as u64, u32_at(&end, at + 16).ok_or_else(|| bad("end record"))? as u64);
    if count == 0xFFFF || dir_at == 0xFFFF_FFFF || dir_at + dir_size > len {
        return Err(bad("ZIP64 or a directory past the end"));
    }
    r.seek(SeekFrom::Start(dir_at))?;
    let mut dir = vec![0u8; dir_size as usize];
    r.read_exact(&mut dir)?;
    let mut out = Vec::with_capacity(count);
    let mut p = 0usize;
    for _ in 0..count {
        if u32_at(&dir, p) != Some(0x0201_4b50) {
            return Err(bad("a directory entry"));
        }
        let field = |o: usize| u16_at(&dir, p + o).ok_or_else(|| bad("a directory entry"));
        let word = |o: usize| u32_at(&dir, p + o).ok_or_else(|| bad("a directory entry"));
        let (method, packed, size) = (field(10)?, word(20)? as u64, word(24)? as u64);
        let (name_len, extra_len, comment_len) = (field(28)? as usize, field(30)? as usize, field(32)? as usize);
        let header = word(42)? as u64;
        let name = String::from_utf8_lossy(dir.get(p + 46..p + 46 + name_len).ok_or_else(|| bad("a name"))?).into_owned();
        out.push(Member { name, method, packed, size, header });
        p += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

/// Unpack member `m` into `w`; the bytes written.
pub fn unpack<R: Read + Seek>(r: &mut R, m: &Member, w: &mut impl Write) -> std::io::Result<u64> {
    r.seek(SeekFrom::Start(m.header))?;
    let mut local = [0u8; 30];
    r.read_exact(&mut local)?;
    if u32_at(&local, 0) != Some(0x0403_4b50) {
        return Err(bad("a local header"));
    }
    let skip = u16_at(&local, 26).unwrap_or(0) as i64 + u16_at(&local, 28).unwrap_or(0) as i64;
    r.seek(SeekFrom::Current(skip))?;
    let packed = r.take(m.packed);
    let n = match m.method {
        0 => std::io::copy(&mut { packed }, w)?,
        8 => std::io::copy(&mut flate2::read::DeflateDecoder::new(packed), w)?,
        other => return Err(bad(&format!("method {other}"))),
    };
    if n != m.size {
        return Err(bad("a member shorter or longer than its directory entry says"));
    }
    Ok(n)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A zip of `files`, the first stored and the others deflated, as
    /// PowerShell's Compress-Archive and the upstream release write them.
    pub(crate) fn make(files: &[(&str, &[u8])]) -> Vec<u8> {
        let members: Vec<(&str, u16, Vec<u8>, usize)> = files
            .iter()
            .enumerate()
            .map(|(k, (name, bytes))| {
                if k == 0 {
                    return (*name, 0u16, bytes.to_vec(), bytes.len());
                }
                let mut deflated = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                deflated.write_all(bytes).unwrap();
                (*name, 8u16, deflated.finish().unwrap(), bytes.len())
            })
            .collect();
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, method, data, size) in &members {
            let at = out.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&[20, 0, 0, 0]);
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(*size as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(data);
            dir.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            dir.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
            dir.extend_from_slice(&method.to_le_bytes());
            dir.extend_from_slice(&[0; 8]);
            dir.extend_from_slice(&(data.len() as u32).to_le_bytes());
            dir.extend_from_slice(&(*size as u32).to_le_bytes());
            dir.extend_from_slice(&(name.len() as u16).to_le_bytes());
            dir.extend_from_slice(&[0; 12]);
            dir.extend_from_slice(&at.to_le_bytes());
            dir.extend_from_slice(name.as_bytes());
        }
        let dir_at = out.len() as u32;
        out.extend_from_slice(&dir);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(members.len() as u16).to_le_bytes());
        out.extend_from_slice(&(members.len() as u16).to_le_bytes());
        out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
        out.extend_from_slice(&dir_at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn stored_and_deflated_members_unpack_to_their_bytes() {
        let mut r = std::io::Cursor::new(make(&[("a.txt", b"hello"), ("ggml.dll", &b"ggml ".repeat(100))]));
        let list = members(&mut r).unwrap();
        assert_eq!(list.iter().map(|m| (m.name.as_str(), m.size)).collect::<Vec<_>>(), [("a.txt", 5), ("ggml.dll", 500)]);
        let mut out = Vec::new();
        unpack(&mut r, &list[1], &mut out).unwrap();
        assert_eq!(out, b"ggml ".repeat(100));
        out.clear();
        unpack(&mut r, &list[0], &mut out).unwrap();
        assert_eq!(out, b"hello");
        assert!(members(&mut std::io::Cursor::new(b"not a zip at all, but long enough to search".to_vec())).is_err());
    }
}
