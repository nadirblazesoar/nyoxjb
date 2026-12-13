// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! The bundled Path of Building Lua code (`assets/pob.pack`, written by
//! `examples/pack_pob.rs`).
//!
//! Format: the magic `VXPOB1\n`, then one zlib stream holding a little-endian `u32`
//! file count and, per file, a `u16` path length, the path (`src/Modules/Main.lua`,
//! `runtime/lua/xml.lua`; relative to the Path of Building checkout, `/`-separated),
//! a `u32` data length and the data.

use std::collections::HashMap;
use std::io::Read;

use crate::Error;

const MAGIC: &[u8] = b"VXPOB1\n";

/// The pack compiled into the binary.
pub(crate) static PACK: &[u8] = include_bytes!("../assets/pob.pack");

/// File path → contents.
pub(crate) type Files = HashMap<String, Vec<u8>>;

pub(crate) fn unpack(pack: &[u8]) -> Result<Files, Error> {
    let body = pack.strip_prefix(MAGIC).ok_or(Error::Pack("bad magic"))?;
    let mut raw = Vec::with_capacity(40 << 20);
    flate2::read::ZlibDecoder::new(body)
        .read_to_end(&mut raw)
        .map_err(|_| Error::Pack("corrupt data"))?;

    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], Error> {
        let end = at
            .checked_add(n)
            .filter(|&e| e <= raw.len())
            .ok_or(Error::Pack("truncated"))?;
        let bytes = &raw[at..end];
        at = end;
        Ok(bytes)
    };
    let count = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes"));
    let mut files = HashMap::with_capacity(count as usize);
    for _ in 0..count {
        let len = u16::from_le_bytes(take(2)?.try_into().expect("2 bytes")) as usize;
        let name = std::str::from_utf8(take(len)?)
            .map_err(|_| Error::Pack("bad file name"))?
            .to_owned();
        let len = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes")) as usize;
        files.insert(name, take(len)?.to_vec());
    }
    Ok(files)
}

/// Resolves a path the Lua code opens to a pack path. Path of Building runs with its
/// `src` folder as the working directory: `Modules/Main.lua` → `src/Modules/Main.lua`,
/// `../runtime/lua/xml.lua` → `runtime/lua/xml.lua`. Absolute paths (the user folder
/// Path of Building would keep its settings in) resolve to nothing.
pub(crate) fn resolve(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = vec!["src"];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_resolve_from_the_src_folder() {
        assert_eq!(resolve("Modules/Main.lua").as_deref(), Some("src/Modules/Main.lua"));
        assert_eq!(resolve("./Classes\\Item.lua").as_deref(), Some("src/Classes/Item.lua"));
        assert_eq!(
            resolve("../runtime/lua/sha1/init.lua").as_deref(),
            Some("runtime/lua/sha1/init.lua")
        );
        assert_eq!(resolve("/Settings.xml"), None);
        assert_eq!(resolve("C:/Users/x/Settings.xml"), None);
        assert_eq!(resolve("../../outside.lua"), None);
    }

    #[test]
    fn the_bundled_pack_reads() {
        let files = unpack(PACK).expect("pack");
        assert!(files.contains_key("src/HeadlessWrapper.lua"));
        assert!(files.contains_key("src/Modules/CalcOffence.lua"));
        assert!(files.contains_key("runtime/lua/xml.lua"));
        assert!(
            files
                .keys()
                .any(|k| k.starts_with("src/TreeData/") && k.ends_with("/tree.lua"))
        );
        assert!(!files.keys().any(|k| k.starts_with("src/Export/")));
    }
}
