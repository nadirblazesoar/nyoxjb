//! Just enough of the zip format to take one file out of a release package: the
//! central directory, stored and deflated entries, CRC-32 check. No zip64, no
//! encryption (a release zip of a few MB needs neither).

use std::io::Read;
use std::path::Path;

use crate::UpdateError;

/// Upper bound for an extracted file (zip-bomb guard); the exe is a few tens of MB.
const MAX_ENTRY: u64 = 512 * 1024 * 1024;

fn bad(msg: impl Into<String>) -> UpdateError {
    UpdateError::BadPackage(msg.into())
}

fn u16_at(b: &[u8], at: usize) -> Result<u16, UpdateError> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| bad("truncated zip"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, UpdateError> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| bad("truncated zip"))
}

/// One central-directory entry.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Path inside the archive with `/` separators.
    pub name: String,
    method: u16,
    flags: u16,
    crc: u32,
    compressed: u64,
    size: u64,
    local_offset: u64,
}

impl Entry {
    /// Last path component.
    pub fn file_name(&self) -> &str {
        self.name.rsplit(['/', '\\']).next().unwrap_or(&self.name)
    }
}

/// Lists the archive's entries.
pub fn entries(zip: &[u8]) -> Result<Vec<Entry>, UpdateError> {
    // End of central directory: 22 bytes + a comment of up to 64 KiB, at the very end.
    const EOCD: u32 = 0x0605_4b50;
    let min = zip.len().checked_sub(22).ok_or_else(|| bad("not a zip file"))?;
    let lowest = min.saturating_sub(0xFFFF);
    let eocd = (lowest..=min)
        .rev()
        .find(|&i| u32_at(zip, i).ok() == Some(EOCD))
        .ok_or_else(|| bad("not a zip file"))?;
    let count = u16_at(zip, eocd + 10)? as usize;
    let cd_size = u32_at(zip, eocd + 12)? as usize;
    let cd_offset = u32_at(zip, eocd + 16)? as usize;
    if count == 0xFFFF || cd_offset == 0xFFFF_FFFF {
        return Err(bad("zip64 archives are not supported"));
    }
    if cd_offset.checked_add(cd_size).is_none_or(|end| end > zip.len()) {
        return Err(bad("central directory out of range"));
    }
    let mut out = Vec::with_capacity(count);
    let mut at = cd_offset;
    for _ in 0..count {
        if u32_at(zip, at)? != 0x0201_4b50 {
            return Err(bad("broken central directory"));
        }
        let flags = u16_at(zip, at + 8)?;
        let method = u16_at(zip, at + 10)?;
        let crc = u32_at(zip, at + 16)?;
        let compressed = u32_at(zip, at + 20)?;
        let size = u32_at(zip, at + 24)?;
        let name_len = u16_at(zip, at + 28)? as usize;
        let extra_len = u16_at(zip, at + 30)? as usize;
        let comment_len = u16_at(zip, at + 32)? as usize;
        let local_offset = u32_at(zip, at + 42)?;
        if compressed == u32::MAX || size == u32::MAX || local_offset == u32::MAX {
            return Err(bad("zip64 archives are not supported"));
        }
        let name = zip
            .get(at + 46..at + 46 + name_len)
            .ok_or_else(|| bad("truncated zip"))?;
        // Bit 11: UTF-8 name; otherwise CP437, which matches for the ASCII names we look for.
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        out.push(Entry {
            name,
            method,
            flags,
            crc,
            compressed: compressed.into(),
            size: size.into(),
            local_offset: local_offset.into(),
        });
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

/// Decompresses `entry` and checks its size and CRC-32.
pub fn read_entry(zip: &[u8], entry: &Entry) -> Result<Vec<u8>, UpdateError> {
    if entry.flags & 1 != 0 {
        return Err(bad("encrypted zip entries are not supported"));
    }
    if entry.size > MAX_ENTRY {
        return Err(bad("zip entry too large"));
    }
    let lo = entry.local_offset as usize;
    if u32_at(zip, lo)? != 0x0403_4b50 {
        return Err(bad("broken local header"));
    }
    let start = lo + 30 + u16_at(zip, lo + 26)? as usize + u16_at(zip, lo + 28)? as usize;
    let data = start
        .checked_add(entry.compressed as usize)
        .and_then(|end| zip.get(start..end))
        .ok_or_else(|| bad("zip entry out of range"))?;
    let out = match entry.method {
        0 => data.to_vec(),
        8 => {
            let mut out = Vec::with_capacity(entry.size as usize);
            flate2::read::DeflateDecoder::new(data)
                .take(MAX_ENTRY + 1)
                .read_to_end(&mut out)
                .map_err(|e| bad(format!("deflate: {e}")))?;
            out
        }
        m => return Err(bad(format!("unsupported zip compression method {m}"))),
    };
    if out.len() as u64 != entry.size {
        return Err(bad("zip entry size mismatch"));
    }
    let mut crc = flate2::Crc::new();
    crc.update(&out);
    if crc.sum() != entry.crc {
        return Err(bad("zip entry CRC mismatch"));
    }
    Ok(out)
}

/// Extracts the file called `file_name` (case-insensitive; the shallowest one if the
/// archive has several) to `out`.
pub fn extract_named(zip_path: &Path, file_name: &str, out: &Path) -> Result<(), UpdateError> {
    let zip = std::fs::read(zip_path).map_err(|e| UpdateError::Io(format!("{}: {e}", zip_path.display())))?;
    let entry = entries(&zip)?
        .into_iter()
        .filter(|e| !e.name.ends_with('/') && e.file_name().eq_ignore_ascii_case(file_name))
        .min_by_key(|e| e.name.matches('/').count())
        .ok_or_else(|| bad(format!("{file_name} is not in the package")))?;
    let bytes = read_entry(&zip, &entry)?;
    std::fs::write(out, bytes).map_err(|e| UpdateError::Io(format!("{}: {e}", out.display())))
}

/// Minimal zip writer for tests: stored or deflated entries, no data descriptors.
#[cfg(test)]
pub(crate) fn write_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, deflate) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let body = if *deflate {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        } else {
            data.to_vec()
        };
        let method: u16 = if *deflate { 8 } else { 0 };
        let offset = out.len() as u32;
        let mut common = Vec::new();
        common.extend_from_slice(&20u16.to_le_bytes()); // version needed
        common.extend_from_slice(&0x0800u16.to_le_bytes()); // flags: UTF-8 names
        common.extend_from_slice(&method.to_le_bytes());
        common.extend_from_slice(&[0, 0, 0x21, 0]); // time, date
        common.extend_from_slice(&crc.sum().to_le_bytes());
        common.extend_from_slice(&(body.len() as u32).to_le_bytes());
        common.extend_from_slice(&(data.len() as u32).to_le_bytes());
        common.extend_from_slice(&(name.len() as u16).to_le_bytes());
        common.extend_from_slice(&0u16.to_le_bytes()); // extra
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&body);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&common);
        central.extend_from_slice(&[0; 6]); // comment len, disk, internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_and_deflated_entries() {
        let exe: Vec<u8> = b"MZ"
            .iter()
            .copied()
            .chain((0..50_000u32).map(|i| (i % 251) as u8))
            .collect();
        let zip = write_zip(&[
            ("README.md", b"# Valtrix\n", false),
            ("licenses/OFL.txt", b"SIL OFL 1.1", true),
            ("nested/valtrix.exe", b"MZ wrong one", false),
            ("valtrix.exe", &exe, true),
        ]);
        let list = entries(&zip).unwrap();
        assert_eq!(list.len(), 4);
        assert_eq!(list[1].name, "licenses/OFL.txt");
        assert_eq!(list[1].file_name(), "OFL.txt");
        assert_eq!(read_entry(&zip, &list[0]).unwrap(), b"# Valtrix\n");
        assert_eq!(read_entry(&zip, &list[3]).unwrap(), exe);

        let dir = std::env::temp_dir().join(format!("valtrix-zip-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (zp, out) = (dir.join("p.zip"), dir.join("out.exe"));
        std::fs::write(&zp, &zip).unwrap();
        // Root-level entry wins over the nested one; name match ignores case.
        extract_named(&zp, "VALTRIX.EXE", &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), exe);
        // A package with everything in one folder (either separator).
        for name in ["Valtrix/valtrix.exe", "Valtrix\\valtrix.exe"] {
            let zip = write_zip(&[("Valtrix/README.md", b"readme", false), (name, &exe, true)]);
            std::fs::write(&zp, &zip).unwrap();
            extract_named(&zp, "valtrix.exe", &out).unwrap();
            assert_eq!(std::fs::read(&out).unwrap(), exe);
        }
        assert!(matches!(
            extract_named(&zp, "missing.exe", &out),
            Err(UpdateError::BadPackage(_))
        ));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn damaged_archives_are_rejected() {
        let zip = write_zip(&[("valtrix.exe", b"MZ payload payload payload", false)]);
        // Flip a payload byte: CRC mismatch.
        let mut bad_crc = zip.clone();
        let at = 30 + "valtrix.exe".len() + 4;
        bad_crc[at] ^= 0xFF;
        let list = entries(&bad_crc).unwrap();
        assert!(matches!(read_entry(&bad_crc, &list[0]), Err(UpdateError::BadPackage(m)) if m.contains("CRC")));
        // Truncated: no end-of-central-directory record.
        assert!(entries(&zip[..zip.len() - 10]).is_err());
        assert!(entries(b"not a zip").is_err());
        assert!(entries(&[]).is_err());
    }
}
