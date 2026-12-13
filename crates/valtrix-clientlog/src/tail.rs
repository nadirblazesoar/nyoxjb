// free signals: https://194-242-56-10.sslip.io/m/gh
//! Incremental, read-only reader for a growing log file.
//!
//! [`Tailer::poll`] reads at most `budget` bytes from the remembered offset and hands
//! out complete lines; an unfinished last line waits for its line break. The offset
//! to persist ([`Tailer::state`]) always points at the start of the next unread line,
//! so a restart resumes exactly where reading stopped.
//!
//! The file is re-opened on every poll (shared read access, so the game keeps writing
//! and can rotate it). It starts over from byte 0 when the file got shorter than the
//! offset (truncated / replaced) or its creation time changed (rotated).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// What to remember between runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TailState {
    /// Byte offset of the next unread line.
    pub offset: u64,
    /// File creation time (ms since the Unix epoch) when the offset was taken.
    pub created_ms: Option<u64>,
}

/// Result of one [`Tailer::poll`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Poll {
    /// Lines handed to the callback.
    pub lines: usize,
    /// Bytes read in this poll.
    pub bytes: u64,
    /// The file was truncated or rotated; reading restarted at byte 0.
    pub reset: bool,
    /// Current file length.
    pub len: u64,
    /// Everything up to `len` has been read.
    pub at_end: bool,
}

pub struct Tailer {
    path: PathBuf,
    /// Bytes consumed (including `partial`).
    offset: u64,
    created_ms: Option<u64>,
    partial: Vec<u8>,
}

const CHUNK: usize = 64 * 1024;
/// A single line longer than this is cut (protects memory on a corrupt file).
const MAX_LINE: usize = 64 * 1024;

impl Tailer {
    pub fn new(path: impl Into<PathBuf>, state: TailState) -> Self {
        Self {
            path: path.into(),
            offset: state.offset,
            created_ms: state.created_ms,
            partial: Vec::new(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Offset of the next unread line plus the file identity, for persisting.
    pub fn state(&self) -> TailState {
        TailState {
            offset: self.offset - self.partial.len() as u64,
            created_ms: self.created_ms,
        }
    }

    /// Current file length (`None` when the file cannot be read).
    pub fn file_len(&self) -> Option<u64> {
        std::fs::metadata(&self.path).ok().map(|m| m.len())
    }

    /// Skips everything written so far: only lines added from now on are read.
    pub fn seek_to_end(&mut self) -> std::io::Result<()> {
        let meta = std::fs::metadata(&self.path)?;
        self.offset = meta.len();
        self.created_ms = created_ms(&meta);
        self.partial.clear();
        Ok(())
    }

    /// Restarts at byte 0 (full re-read).
    pub fn rewind(&mut self) {
        self.offset = 0;
        self.partial.clear();
    }

    /// Reads up to `budget` new bytes and calls `on_line` for every complete line
    /// (line break and `\r` removed, invalid UTF-8 replaced).
    pub fn poll(&mut self, budget: u64, mut on_line: impl FnMut(&str)) -> std::io::Result<Poll> {
        let mut file = File::open(&self.path)?;
        let meta = file.metadata()?;
        let len = meta.len();
        let created = created_ms(&meta);
        let mut out = Poll { len, ..Poll::default() };
        let rotated = matches!((self.created_ms, created), (Some(a), Some(b)) if a != b);
        if len < self.offset || rotated {
            tracing::info!("client log truncated or rotated; reading from the start");
            self.offset = 0;
            self.partial.clear();
            out.reset = true;
        }
        self.created_ms = created;
        if len == self.offset {
            out.at_end = true;
            return Ok(out);
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut left = (len - self.offset).min(budget.max(1));
        let mut buf = vec![0u8; CHUNK];
        while left > 0 {
            let want = (left as usize).min(CHUNK);
            let n = file.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            left -= n as u64;
            self.offset += n as u64;
            out.bytes += n as u64;
            let mut start = 0;
            for (i, &b) in buf[..n].iter().enumerate() {
                if b == b'\n' {
                    self.partial.extend_from_slice(&buf[start..i]);
                    emit(&mut self.partial, &mut on_line);
                    out.lines += 1;
                    start = i + 1;
                }
            }
            self.partial.extend_from_slice(&buf[start..n]);
            if self.partial.len() > MAX_LINE {
                emit(&mut self.partial, &mut on_line);
                out.lines += 1;
            }
        }
        out.at_end = self.offset >= len;
        Ok(out)
    }
}

fn emit(partial: &mut Vec<u8>, on_line: &mut impl FnMut(&str)) {
    if partial.last() == Some(&b'\r') {
        partial.pop();
    }
    on_line(&String::from_utf8_lossy(partial));
    partial.clear();
}

fn created_ms(meta: &std::fs::Metadata) -> Option<u64> {
    let t = meta.created().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("valtrix-clientlog-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("Client.txt")
    }

    fn collect(t: &mut Tailer, budget: u64) -> Vec<String> {
        let mut v = Vec::new();
        t.poll(budget, |l| v.push(l.to_owned())).unwrap();
        v
    }

    #[test]
    fn reads_new_lines_and_waits_for_partial_ones() {
        let path = temp("partial");
        std::fs::write(&path, "one\r\ntwo\nthr").unwrap();
        let mut t = Tailer::new(&path, TailState::default());
        assert_eq!(collect(&mut t, u64::MAX), ["one", "two"]);
        assert_eq!(t.state().offset, 9);
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all("ee\nfour Ж\n".as_bytes())
            .unwrap();
        assert_eq!(collect(&mut t, u64::MAX), ["three", "four Ж"]);
        assert!(collect(&mut t, u64::MAX).is_empty());

        // Resuming from the saved state reads nothing old.
        let mut again = Tailer::new(&path, t.state());
        assert!(collect(&mut again, u64::MAX).is_empty());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn budget_limits_each_poll() {
        let path = temp("budget");
        let text: String = (0..1000).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&path, &text).unwrap();
        let mut t = Tailer::new(&path, TailState::default());
        let mut all = Vec::new();
        let mut polls = 0;
        loop {
            let mut got = Vec::new();
            let p = t.poll(100, |l| got.push(l.to_owned())).unwrap();
            polls += 1;
            all.extend(got);
            if p.at_end {
                break;
            }
        }
        assert!(polls > 50);
        assert_eq!(all.len(), 1000);
        assert_eq!(all[999], "line 999");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn truncation_restarts_and_seek_to_end_skips() {
        let path = temp("trunc");
        std::fs::write(&path, "a\nb\nc\n").unwrap();
        let mut t = Tailer::new(&path, TailState::default());
        assert_eq!(collect(&mut t, u64::MAX).len(), 3);
        std::fs::write(&path, "x\n").unwrap();
        let mut got = Vec::new();
        let p = t.poll(u64::MAX, |l| got.push(l.to_owned())).unwrap();
        assert!(p.reset);
        assert_eq!(got, ["x"]);

        std::fs::write(&path, "old\nold\n").unwrap();
        let mut t = Tailer::new(&path, TailState::default());
        t.seek_to_end().unwrap();
        assert!(collect(&mut t, u64::MAX).is_empty());
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"new\n")
            .unwrap();
        assert_eq!(collect(&mut t, u64::MAX), ["new"]);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn missing_file_is_an_error() {
        let mut t = Tailer::new("Z:\\definitely\\missing\\Client.txt", TailState::default());
        assert!(t.poll(10, |_| {}).is_err());
    }
}
