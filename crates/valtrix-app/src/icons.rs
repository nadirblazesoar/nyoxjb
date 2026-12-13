//! Icon layer: item, unique, gem and passive tree art as egui textures.
//!
//! The art ships in one bundled pack (`assets/icons/icons.pack`, built by
//! `tools/repoe_icons.py` + `examples/pack_icons.rs`): item / unique / skill gem / rune / essence art
//! extracted via RePoE and Path of Building's passive tree sprite sheets, all
//! © Grinding Gear Games (see `assets/icons/SOURCE.txt`). Nothing is downloaded at
//! runtime. An image is decoded on first use on a background thread (the UI never
//! waits) and kept as a texture; names missing from the pack return `None` and the
//! page draws its placeholder.
//!
//! Pack format (little-endian): `VXICONS1`, `u32` image count, per image
//! `u32 offset, u32 length, u16 width, u16 height` (offsets into the data block),
//! `u32` name count, per name `u16 length, UTF-8 name, u32 image index`, then the
//! image data (WebP). Names: `base:<base type>`, `unique:<unique name>`,
//! `gem:<gem name>`, `socket:<rune, soul core or idol>`, `essence:<essence>`,
//! `sheet:tree-icons`, `sheet:tree-frames`.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureId, TextureOptions};

/// Pictures are drawn far smaller than their art (192 px in a 28 px row): without mipmaps
/// most of their pixels are skipped and the edges turn jagged.
pub const PICTURE: TextureOptions = TextureOptions {
    mipmap_mode: Some(TextureFilter::Linear),
    ..TextureOptions::LINEAR
};

static PACK_BYTES: &[u8] = include_bytes!("../assets/icons/icons.pack");

/// What an icon is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IconKey {
    /// Item base type (`Vile Robe`).
    Base(String),
    /// Unique item name (`Crown of Eyes`).
    Unique(String),
    /// Gem name (`Fireball`, `Fire Penetration II`).
    Gem(String),
    /// Rune, soul core or idol (`Greater Desert Rune`).
    Socketable(String),
    /// Essence (`Perfect Essence of Flames`).
    Essence(String),
    Sheet(Sheet),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sheet {
    /// Passive tree node icons (Path of Building's `skills.webp`).
    TreeIcons,
    /// Passive tree node frames (`frame.webp`).
    TreeFrames,
}

impl IconKey {
    fn pack_name(&self) -> String {
        match self {
            IconKey::Base(n) => format!("base:{n}"),
            IconKey::Unique(n) => format!("unique:{n}"),
            IconKey::Gem(n) => format!("gem:{n}"),
            IconKey::Socketable(n) => format!("socket:{n}"),
            IconKey::Essence(n) => format!("essence:{n}"),
            IconKey::Sheet(Sheet::TreeIcons) => "sheet:tree-icons".into(),
            IconKey::Sheet(Sheet::TreeFrames) => "sheet:tree-frames".into(),
        }
    }
}

/// The parsed pack index.
struct Pack {
    /// (offset into `data`, length, width, height).
    images: Vec<(usize, usize, u16, u16)>,
    names: HashMap<String, u32>,
    data: &'static [u8],
}

impl Pack {
    fn parse(b: &'static [u8]) -> Option<Pack> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Option<&'static [u8]> {
            let s = b.get(at..at + n)?;
            at += n;
            Some(s)
        };
        if take(8)? != b"VXICONS1" {
            return None;
        }
        let u32_ = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let u16_ = |s: &[u8]| u16::from_le_bytes([s[0], s[1]]);
        let count = u32_(take(4)?) as usize;
        let mut images = Vec::with_capacity(count);
        for _ in 0..count {
            let e = take(12)?;
            images.push((
                u32_(&e[0..4]) as usize,
                u32_(&e[4..8]) as usize,
                u16_(&e[8..10]),
                u16_(&e[10..12]),
            ));
        }
        let n = u32_(take(4)?) as usize;
        let mut names = HashMap::with_capacity(n);
        for _ in 0..n {
            let len = u16_(take(2)?) as usize;
            let name = std::str::from_utf8(take(len)?).ok()?.to_owned();
            names.insert(name, u32_(take(4)?));
        }
        let data = &b[at..];
        let total: usize = images.iter().map(|i| i.1).sum();
        (data.len() == total).then_some(Pack { images, names, data })
    }

    fn bytes(&self, i: u32) -> Option<&'static [u8]> {
        let (off, len, _, _) = *self.images.get(i as usize)?;
        self.data.get(off..off + len)
    }
}

fn pack() -> Option<&'static Pack> {
    static PACK: OnceLock<Option<Pack>> = OnceLock::new();
    PACK.get_or_init(|| {
        let p = Pack::parse(PACK_BYTES);
        if p.is_none() {
            tracing::warn!("icon pack unreadable");
        }
        p
    })
    .as_ref()
}

enum State {
    Pending,
    Ready(TextureHandle),
    Missing,
}

struct Shared {
    states: HashMap<IconKey, State>,
    /// Decoded on the icon thread, uploaded on the next `get`.
    decoded: Vec<(IconKey, Option<ColorImage>)>,
}

/// Icon textures by key; decoding happens on one background thread.
pub struct Icons {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<(IconKey, u32)>,
}

impl Icons {
    pub fn new(ctx: &Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            states: HashMap::new(),
            decoded: Vec::new(),
        }));
        let (tx, rx) = channel();
        let worker_shared = shared.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("valtrix-icons".into())
            .spawn(move || worker(rx, worker_shared, ctx));
        if let Err(e) = spawned {
            tracing::warn!("icon thread not started: {e}");
        }
        Self { shared, tx }
    }

    /// Whether the pack has art for `key` (no decoding).
    pub fn has(key: &IconKey) -> bool {
        pack().is_some_and(|p| p.names.contains_key(&key.pack_name()))
    }

    /// The texture for `key`, or `None` while it decodes or when the pack has no art
    /// for it (the caller draws its placeholder). The first call queues the decode.
    pub fn get(&self, ctx: &Context, key: &IconKey) -> Option<TextureId> {
        let mut sh = self.shared.lock().ok()?;
        if !sh.decoded.is_empty() {
            for (k, img) in std::mem::take(&mut sh.decoded) {
                let state = match img {
                    Some(img) => State::Ready(ctx.load_texture(format!("icon:{k:?}"), img, PICTURE)),
                    None => State::Missing,
                };
                sh.states.insert(k, state);
            }
        }
        match sh.states.get(key) {
            Some(State::Ready(t)) => Some(t.id()),
            Some(State::Pending | State::Missing) => None,
            None => {
                let index = pack().and_then(|p| p.names.get(&key.pack_name()).copied());
                let queued = index.is_some_and(|i| self.tx.send((key.clone(), i)).is_ok());
                sh.states
                    .insert(key.clone(), if queued { State::Pending } else { State::Missing });
                None
            }
        }
    }

    /// The first of `keys` the pack has art for.
    pub fn first(&self, ctx: &Context, keys: &[IconKey]) -> Option<TextureId> {
        keys.iter().find(|k| Self::has(k)).and_then(|k| self.get(ctx, k))
    }
}

fn worker(rx: Receiver<(IconKey, u32)>, shared: Arc<Mutex<Shared>>, ctx: Context) {
    while let Ok((key, index)) = rx.recv() {
        let img = pack().and_then(|p| p.bytes(index)).and_then(decode);
        if let Ok(mut sh) = shared.lock() {
            sh.decoded.push((key, img));
        }
        ctx.request_repaint();
    }
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// Pack keys to try for a gem name from Path of Building or poe.ninja: the name,
/// then without ` Support`, then a rank (`Close Combat` → `Close Combat I`, `… II`).
pub fn gem_keys(name: &str) -> Vec<IconKey> {
    let name = name.trim();
    let base = name.trim_end_matches(" Support");
    let mut out = vec![IconKey::Gem(name.to_owned())];
    if base != name {
        out.push(IconKey::Gem(base.to_owned()));
    }
    for rank in ["I", "II", "III"] {
        out.push(IconKey::Gem(format!("{base} {rank}")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_reads_and_decodes() {
        let p = pack().expect("pack");
        assert!(p.names.len() > 1000, "{}", p.names.len());
        for key in [
            IconKey::Gem("Fireball".into()),
            IconKey::Base("Vile Robe".into()),
            IconKey::Sheet(Sheet::TreeIcons),
        ] {
            assert!(Icons::has(&key), "{key:?}");
            let i = p.names[&key.pack_name()];
            let img = decode(p.bytes(i).unwrap()).unwrap();
            let (_, _, w, h) = p.images[i as usize];
            assert_eq!(img.resolution(), [w as usize, h as usize]);
        }
        // Item art keeps its aspect (192 px on the long side for a 2×3 body armour).
        let (_, _, w, h) = p.images[p.names["base:Vile Robe"] as usize];
        assert_eq!(w.max(h), 192);
        assert!(w < h);
        // Tree sheets keep the size the sprite rectangles refer to.
        let (_, _, w, h) = p.images[p.names["sheet:tree-icons"] as usize];
        assert_eq!(
            [u32::from(w), u32::from(h)],
            valtrix_build::data::passive_tree().sprites.icons.size
        );
    }

    #[test]
    fn gem_name_fallbacks() {
        assert!(gem_keys("Close Combat").contains(&IconKey::Gem("Close Combat I".into())));
        assert!(gem_keys("Fire Penetration Support").contains(&IconKey::Gem("Fire Penetration".into())));
    }
}
