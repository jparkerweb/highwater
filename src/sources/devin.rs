//! Devin: the plan figures its command line tool writes down each time it runs, and the token
//! counts in its own session store. Highwater opens both read-only.

use crate::model::*;
use std::path::PathBuf;

/// Where the tool keeps its sessions (roaming data on Windows).
pub fn sessions_db() -> Option<PathBuf> {
    let base = if cfg!(windows) { dirs::data_dir()? } else { dirs::home_dir()?.join(".local/share") };
    Some(base.join("devin/cli/sessions.db"))
}

fn status_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        [dirs::cache_dir(), dirs::data_local_dir()].into_iter().flatten().map(|d| d.join("devin/cli")).collect();
    if let Some(h) = dirs::home_dir() {
        v.push(h.join(".cache/devin/cli"));
        v.push(h.join(".local/share/devin/cli"));
    }
    v
}

pub fn read() -> Result<Reading, String> {
    let newest = status_dirs()
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter(|e| e.file_name().to_string_lossy().starts_with("user_status."))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .ok_or("Run Devin once on this computer so it records its plan.")?;
    let bytes = std::fs::read(newest.path()).map_err(|_| UNOPENED)?;
    record(&bytes)
}

pub(crate) const UNOPENED: &str = "Devin's plan record couldn't be opened. It will be tried again at the next check.";
pub(crate) const UNKNOWN: &str = "Devin's plan record is in a form Highwater doesn't know. Updating Highwater may help.";
pub(crate) const NO_ALLOWANCE: &str = "This Devin plan doesn't report an allowance. Forget it under Settings, Accounts if you don't need it.";

pub(crate) fn record(bytes: &[u8]) -> Result<Reading, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| UNKNOWN)?;
    let at = v["fetched_at_secs"].as_i64().unwrap_or(0);
    let payload = base64(v["payload"].as_str().unwrap_or(""));
    parse(&payload, at).ok_or_else(|| NO_ALLOWANCE.into())
}

/// The plan record is a protocol-buffer message; only the plan part (field 13) is looked at.
pub fn parse(payload: &[u8], at: i64) -> Option<Reading> {
    let user = fields(payload)?;
    let plan = fields(bytes(&user, 13)?)?;
    let info = bytes(&plan, 1).and_then(fields).unwrap_or_default();
    let name = bytes(&info, 2).and_then(|b| std::str::from_utf8(b).ok()).map(short_plan);
    let stamp = |f| bytes(&plan, f).and_then(fields).and_then(|t| int(&t, 1));

    // Plans with a weekly quota. These field numbers are a best guess, so the values must make sense.
    if let (Some(week), Some(resets)) = (int(&plan, 15), int(&plan, 18)) {
        if (0..=100).contains(&week) && (at - WEEK..at + 2 * WEEK).contains(&resets) {
            let main = Limit { label: "Week".into(), used: 100.0 - week as f32, resets_at: resets, window: WEEK };
            return Some(Reading { at, main, session: None, caps: vec![], plan: name, credits: vec![] });
        }
    }
    // Plans with a monthly amount of work units: how many are used, out of how many.
    let (used, total) = (double(&plan, 19)?, double(&plan, 20).or(double(&plan, 23))?);
    let (start, end) = (stamp(2)?, stamp(3)?);
    if total <= 0.0 || end <= start {
        return None;
    }
    let main = Limit {
        label: format!("{used:.0} of {total:.0} units"),
        used: (used / total * 100.0) as f32,
        resets_at: end,
        window: end - start,
    };
    Some(Reading { at, main, session: None, caps: vec![], plan: name, credits: vec![] })
}

fn short_plan(p: &str) -> String {
    let inner = p.split_once('(').map(|(_, r)| r.trim_end_matches(')')).unwrap_or(p);
    inner.to_uppercase()
}

#[derive(Clone, Copy)]
enum Val<'a> {
    Int(u64),
    Double(f64),
    Bytes(&'a [u8]),
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let c = *b.get(*i)?;
        *i += 1;
        out |= ((c & 127) as u64) << shift;
        if c < 128 {
            return Some(out);
        }
    }
    None
}

fn fields(b: &[u8]) -> Option<Vec<(u64, Val<'_>)>> {
    let (mut i, mut out) = (0, Vec::new());
    while i < b.len() {
        let tag = varint(b, &mut i)?;
        let v = match tag & 7 {
            0 => Val::Int(varint(b, &mut i)?),
            1 => {
                let v = f64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?);
                i += 8;
                Val::Double(v)
            }
            2 => {
                let n = varint(b, &mut i)? as usize;
                let v = b.get(i..i.checked_add(n)?)?;
                i += n;
                Val::Bytes(v)
            }
            5 => {
                i += 4;
                continue;
            }
            _ => return None,
        };
        out.push((tag >> 3, v));
    }
    Some(out)
}

fn bytes<'a>(f: &[(u64, Val<'a>)], n: u64) -> Option<&'a [u8]> {
    f.iter().find_map(|(k, v)| if let (true, Val::Bytes(b)) = (*k == n, v) { Some(*b) } else { None })
}
fn int(f: &[(u64, Val)], n: u64) -> Option<i64> {
    f.iter().find_map(|(k, v)| if let (true, Val::Int(i)) = (*k == n, v) { Some(*i as i64) } else { None })
}
fn double(f: &[(u64, Val)], n: u64) -> Option<f64> {
    f.iter().find_map(|(k, v)| if let (true, Val::Double(d)) = (*k == n, v) { Some(*d) } else { None })
}

fn base64(s: &str) -> Vec<u8> {
    let (mut acc, mut bits, mut out) = (0u32, 0, Vec::with_capacity(s.len() * 3 / 4));
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_record_form_is_told_so() { assert_eq!(record(b"not json").unwrap_err(), UNKNOWN); }
    #[test]
    fn an_empty_payload_has_no_allowance() { assert_eq!(record(br#"{"fetched_at_secs":5,"payload":""}"#).unwrap_err(), NO_ALLOWANCE); }

    fn msg(f: u32, b: &[u8]) -> Vec<u8> {
        let mut v = num((f << 3 | 2) as u64);
        v.extend(num(b.len() as u64));
        v.extend(b);
        v
    }
    fn num(mut n: u64) -> Vec<u8> {
        let mut b = Vec::new();
        while n > 127 {
            b.push((n & 127) as u8 | 128);
            n >>= 7;
        }
        b.push(n as u8);
        b
    }
    fn stamp(f: u32, t: u64) -> Vec<u8> {
        let mut b = vec![8];
        b.extend(num(t));
        msg(f, &b)
    }

    #[test]
    fn monthly_units() {
        let mut plan = msg(1, &msg(2, b"Platform (Enterprise)"));
        plan.extend(stamp(2, 1_795_680_000));
        plan.extend(stamp(3, 1_798_272_000));
        for (f, v) in [(19u64, 62.5f64), (20, 500.0)] {
            plan.extend(num(f << 3 | 1));
            plan.extend(v.to_le_bytes());
        }
        let r = parse(&msg(13, &plan), 5).unwrap();
        assert_eq!((r.main.used, r.main.resets_at, r.main.noun()), (12.5, 1_798_272_000, "month"));
        assert_eq!(r.plan.as_deref(), Some("ENTERPRISE"));
        assert!(parse(b"\x08\x01", 5).is_none());
    }

    #[test]
    fn base64_round() {
        assert_eq!(base64("aGlnaHdhdGVy"), b"highwater");
    }
}
