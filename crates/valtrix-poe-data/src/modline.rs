// free signals: https://194-242-56-10.sslip.io/m/gh
//! Parsing of a single stat line, e.g. `Adds 5(1-5) to 82(62-89) Lightning Damage`.

use serde::{Deserialize, Serialize};

/// Trailing marker the game appends to some lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LineMarker {
    Implicit,
    Enchant,
    Rune,
    Crafted,
    Fractured,
    Desecrated,
}

impl LineMarker {
    fn from_word(w: &str) -> Option<Self> {
        Some(match w {
            "implicit" => Self::Implicit,
            "enchant" => Self::Enchant,
            "rune" => Self::Rune,
            "crafted" => Self::Crafted,
            "fractured" => Self::Fractured,
            "desecrated" => Self::Desecrated,
            _ => return None,
        })
    }
}

/// A rolled number with its possible range (advanced copy format only).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RollValue {
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl RollValue {
    /// Position of the roll inside its range, 0.0 = worst, 1.0 = best.
    /// Ranges may be reversed in game text (`48(50-46)% reduced ...`); the
    /// orientation is normalised so that the larger magnitude counts as better.
    pub fn roll_quality(&self) -> Option<f64> {
        let (a, b) = (self.min?, self.max?);
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if (hi - lo).abs() < f64::EPSILON {
            return Some(1.0);
        }
        Some(((self.value - lo) / (hi - lo)).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModLine {
    /// Line exactly as copied.
    pub raw: String,
    /// Human readable text: ranges, markers and reminder text removed.
    pub text: String,
    /// Text with every number replaced by `#` (the shape used by trade stat ids).
    pub template: String,
    pub values: Vec<RollValue>,
    pub marker: Option<LineMarker>,
    pub unscalable: bool,
}

impl ModLine {
    /// Single comparable magnitude of the line: the average for `Adds # to #`,
    /// otherwise the first value.
    pub fn primary_value(&self) -> Option<f64> {
        match self.values.as_slice() {
            [] => None,
            [a, b] if self.template.contains("# to #") => Some((a.value + b.value) / 2.0),
            [first, ..] => Some(first.value),
        }
    }

    /// Range of [`Self::primary_value`] if the advanced format provided it.
    pub fn primary_range(&self) -> Option<(f64, f64)> {
        let norm = |v: &RollValue| -> Option<(f64, f64)> {
            let (a, b) = (v.min?, v.max?);
            Some(if a <= b { (a, b) } else { (b, a) })
        };
        match self.values.as_slice() {
            [] => None,
            [a, b] if self.template.contains("# to #") => {
                let (a, b) = (norm(a)?, norm(b)?);
                Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
            }
            [first, ..] => norm(first),
        }
    }

    pub fn roll_quality(&self) -> Option<f64> {
        let (lo, hi) = self.primary_range()?;
        let v = self.primary_value()?;
        if (hi - lo).abs() < f64::EPSILON {
            return Some(1.0);
        }
        Some(((v - lo) / (hi - lo)).clamp(0.0, 1.0))
    }
}

/// Parse a stat line. Never fails: unknown shapes simply produce no values.
pub fn parse_mod_line(raw: &str) -> ModLine {
    let mut work = raw.trim().to_owned();

    let mut unscalable = false;
    for suffix in [" — Unscalable Value", " - Unscalable Value"] {
        if let Some(stripped) = work.strip_suffix(suffix) {
            work = stripped.to_owned();
            unscalable = true;
        }
    }

    // Trailing `(marker)`; there can only be one in practice, but loop to be safe.
    let mut marker = None;
    while let Some(open) = work.rfind(" (") {
        if !work.ends_with(')') {
            break;
        }
        let word = &work[open + 2..work.len() - 1];
        match LineMarker::from_word(word) {
            Some(m) => {
                marker.get_or_insert(m);
                work.truncate(open);
            }
            None => break,
        }
    }

    let (text, template, values) = scan_numbers(&work);
    ModLine {
        raw: raw.trim().to_owned(),
        text: strip_reminder(&text),
        template: strip_reminder(&template),
        values,
        marker,
        unscalable,
    }
}

/// Removes parenthesised reminder text that contains letters, e.g. `(Shocked enemies ...)`.
fn strip_reminder(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    let mut buf = String::new();
    for ch in s.chars() {
        match ch {
            '(' => {
                if depth == 0 {
                    buf.clear();
                }
                depth += 1;
                buf.push(ch);
            }
            ')' if depth > 0 => {
                depth -= 1;
                buf.push(ch);
                if depth == 0 {
                    if !buf.chars().any(|c| c.is_alphabetic()) {
                        out.push_str(&buf);
                    }
                    buf.clear();
                }
            }
            _ if depth > 0 => buf.push(ch),
            _ => out.push(ch),
        }
    }
    out.push_str(&buf);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads a number starting at `i` (digits with optional thousands commas and decimals).
fn read_number(b: &[u8], mut i: usize) -> Option<(f64, usize)> {
    let start = i;
    let mut s = String::new();
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_digit() {
            s.push(c as char);
            i += 1;
        } else if c == b',' && i + 1 < b.len() && b[i + 1].is_ascii_digit() && !s.is_empty() {
            // thousands separator: "1,043"
            i += 1;
        } else if c == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit() && !s.contains('.') {
            s.push('.');
            i += 1;
        } else {
            break;
        }
    }
    if i == start || s.is_empty() {
        return None;
    }
    s.parse().ok().map(|v| (v, i))
}

/// Replaces numbers with `#`, collecting values and `(min-max)` ranges.
fn scan_numbers(s: &str) -> (String, String, Vec<RollValue>) {
    let b = s.as_bytes();
    let mut text = String::with_capacity(s.len());
    let mut template = String::with_capacity(s.len());
    let mut values = Vec::new();
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        let prev_is_word = i > 0 && (b[i - 1].is_ascii_alphabetic() || b[i - 1] == b'_');
        if b[i].is_ascii_digit()
            && !prev_is_word
            && let Some((value, mut end)) = read_number(b, i)
        {
            text.push_str(&s[last..i]);
            template.push_str(&s[last..i]);
            let number_text = &s[i..end];
            let mut roll = RollValue {
                value,
                min: None,
                max: None,
            };
            // Optional "(min-max)" right after the number.
            if end < b.len()
                && b[end] == b'('
                && let Some((lo, j)) = read_number(b, end + 1)
                && j < b.len()
                && b[j] == b'-'
                && let Some((hi, k)) = read_number(b, j + 1)
                && k < b.len()
                && b[k] == b')'
            {
                roll.min = Some(lo);
                roll.max = Some(hi);
                end = k + 1;
            }
            text.push_str(number_text);
            template.push('#');
            values.push(roll);
            i = end;
            last = end;
            continue;
        }
        // advance by one UTF-8 char
        let ch_len = s[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }
    text.push_str(&s[last..]);
    template.push_str(&s[last..]);
    (text, template, values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_damage_with_ranges() {
        let l = parse_mod_line("Adds 5(1-5) to 82(62-89) Lightning Damage");
        assert_eq!(l.text, "Adds 5 to 82 Lightning Damage");
        assert_eq!(l.template, "Adds # to # Lightning Damage");
        assert_eq!(l.values.len(), 2);
        assert_eq!(l.values[1].min, Some(62.0));
        assert_eq!(l.primary_value(), Some(43.5));
    }

    #[test]
    fn plus_sign_kept_in_template() {
        let l = parse_mod_line("+57(41-60) to Accuracy Rating");
        assert_eq!(l.template, "+# to Accuracy Rating");
        assert_eq!(l.text, "+57 to Accuracy Rating");
    }

    #[test]
    fn markers_and_decimals() {
        let l = parse_mod_line("Adds 54(37-55) to 94(63-94) Physical Damage (desecrated)");
        assert_eq!(l.marker, Some(LineMarker::Desecrated));
        let l = parse_mod_line("Leeches 7.59(7-7.9)% of Physical Damage as Mana");
        assert_eq!(l.values[0].value, 7.59);
        assert_eq!(l.values[0].max, Some(7.9));
        assert_eq!(l.template, "Leeches #% of Physical Damage as Mana");
    }

    #[test]
    fn reversed_range_quality() {
        let l = parse_mod_line("48(50-46)% reduced Duration of Bleeding on You");
        let q = l.roll_quality().unwrap();
        assert!((q - 0.5).abs() < 1e-9);
    }

    #[test]
    fn unscalable_suffix() {
        let l = parse_mod_line("Area has patches of Shocked Ground — Unscalable Value");
        assert!(l.unscalable);
        assert_eq!(l.text, "Area has patches of Shocked Ground");
    }

    #[test]
    fn reminder_text_removed() {
        let l = parse_mod_line("Gain 10% of Damage as Extra Cold Damage (Converts nothing)");
        assert_eq!(l.template, "Gain #% of Damage as Extra Cold Damage");
    }
}
