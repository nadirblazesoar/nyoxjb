// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Text formatting helpers for the price card.

use egui::Color32;
use egui::text::{LayoutJob, TextFormat};

use crate::i18n::{Tr, fmt1};
use crate::theme::{regular, skin};

pub fn value(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0}", v)
    } else if v.abs() < 10.0 {
        format!("{:.2}", v).trim_end_matches('0').to_owned()
    } else {
        format!("{:.1}", v)
    }
}

pub fn age(t: &Tr, hours: f32) -> String {
    let minutes = (hours * 60.0).round();
    if minutes < 60.0 {
        fmt1(t.minutes_short_fmt, minutes.max(1.0) as u32)
    } else if hours < 48.0 {
        fmt1(t.hours_short_fmt, hours.round() as u32)
    } else {
        fmt1(t.days_short_fmt, (hours / 24.0).round() as u32)
    }
}

pub fn clock(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let local = secs as i64 + local_offset_secs();
    let s = local.rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
}

#[cfg(windows)]
fn local_offset_secs() -> i64 {
    // Avoids a date-time dependency: ask Windows for the current bias.
    #[repr(C)]
    struct SystemTime16([u16; 8]);
    #[repr(C)]
    struct TimeZoneInformation {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SystemTime16,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SystemTime16,
        daylight_bias: i32,
    }
    unsafe extern "system" {
        fn GetTimeZoneInformation(tzi: *mut TimeZoneInformation) -> u32;
    }
    // SAFETY: the struct layout matches TIME_ZONE_INFORMATION.
    unsafe {
        let mut tzi: TimeZoneInformation = std::mem::zeroed();
        let r = GetTimeZoneInformation(&mut tzi);
        let extra = if r == 2 { tzi.daylight_bias } else { tzi.standard_bias };
        -((tzi.bias + extra) as i64) * 60
    }
}

#[cfg(not(windows))]
fn local_offset_secs() -> i64 {
    0
}

/// Mod text with numbers highlighted (game-like readability).
pub fn mod_job(text: &str, color: Color32, size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let normal = TextFormat {
        font_id: regular(size),
        color,
        ..Default::default()
    };
    let number = TextFormat {
        font_id: regular(size),
        color: skin().text,
        ..Default::default()
    };
    let mut buf = String::new();
    let mut in_num = false;
    for ch in text.chars() {
        let is_num = ch.is_ascii_digit() || ((ch == '.' || ch == ',') && in_num);
        if is_num != in_num && !buf.is_empty() {
            job.append(&buf, 0.0, if in_num { number.clone() } else { normal.clone() });
            buf.clear();
        }
        in_num = is_num;
        buf.push(ch);
    }
    if !buf.is_empty() {
        job.append(&buf, 0.0, if in_num { number } else { normal });
    }
    job
}

/// Mod line in the interface language (official trade texts); game text otherwise.
pub fn mod_text(template: &str, text: &str, lang: valtrix_poe_data::trade_data::Lang) -> String {
    valtrix_poe_data::trade_data::localize_line(template, text, lang).unwrap_or_else(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_listing_is_minutes_old() {
        let t = crate::i18n::tr(valtrix_core::config::Language::En);
        let of = |hours: f32| age(t, hours);
        assert_eq!([of(0.0), of(0.2), of(0.999)], ["1m", "12m", "1h"]);
        assert_eq!([of(1.4), of(20.0), of(60.0)], ["1h", "20h", "3d"]);
    }
}
