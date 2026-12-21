//! What the same tokens would have cost at API rates. An estimate for comparison, never a bill.
//! Claude rates are from Anthropic's public price page (December 2026). Models without a known
//! rate are left out of the estimate, and the screens say so. Extra rates can go in prices.toml.

use crate::model::Tokens;
use serde::Deserialize;
use std::sync::OnceLock;

/// Dollars per million tokens.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Rate {
    pub input: f64,
    pub output: f64,
    pub write: f64,
    pub read: f64,
}

const fn r(input: f64, output: f64, write: f64, read: f64) -> Rate {
    Rate { input, output, write, read }
}

/// Longest matching prefix wins.
const BUILT_IN: &[(&str, Rate)] = &[
    ("claude-fable-5-2", r(8.0, 40.0, 10.0, 0.20)),
    ("claude-fable-5-1", r(10.0, 50.0, 12.5, 0.25)),
    ("claude-fable-5", r(10.0, 50.0, 12.5, 1.0)),
    ("claude-opus-5-5", r(4.0, 20.0, 5.0, 0.20)),
    ("claude-opus-5", r(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-8", r(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-7", r(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-6", r(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-5", r(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4", r(15.0, 75.0, 18.75, 1.50)),
    ("claude-sonnet-5-5", r(2.0, 10.0, 2.5, 0.10)),
    ("claude-sonnet-5", r(2.0, 10.0, 2.5, 0.20)),
    ("claude-sonnet-4", r(3.0, 15.0, 3.75, 0.30)),
    ("claude-haiku-5-5", r(0.10, 0.50, 0.125, 0.01)),
    ("claude-haiku-4-5", r(1.0, 5.0, 1.25, 0.10)),
];

static EXTRA: OnceLock<Vec<(String, Rate)>> = OnceLock::new();

fn extra() -> &'static [(String, Rate)] {
    EXTRA.get_or_init(|| {
        std::fs::read_to_string(crate::store::data_dir().join("prices.toml"))
            .ok()
            .and_then(|t| toml::from_str::<std::collections::HashMap<String, Rate>>(&t).ok())
            .map(|m| m.into_iter().collect())
            .unwrap_or_default()
    })
}

pub fn rate(model: &str) -> Option<Rate> {
    let mine = extra().iter().filter(|(p, _)| model.starts_with(p.as_str())).max_by_key(|(p, _)| p.len());
    if let Some((_, r)) = mine {
        return Some(*r);
    }
    BUILT_IN.iter().filter(|(p, _)| model.starts_with(p)).max_by_key(|(p, _)| p.len()).map(|(_, r)| *r)
}

pub fn cost(model: &str, t: &Tokens) -> Option<f64> {
    let r = rate(model)?;
    Some(
        (t.input as f64 * r.input + t.output as f64 * r.output + t.written as f64 * r.write + t.cached as f64 * r.read)
            / 1e6,
    )
}

/// "claude-opus-5-5-20260901" reads as "Opus 5.5".
pub fn model_label(model: &str) -> String {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    let mut words: Vec<String> = Vec::new();
    for part in m.split(['-', '_', ' ']).filter(|p| !p.is_empty()) {
        if part.len() >= 8 && part.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let number = |s: &str| s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        match words.last_mut() {
            Some(w) if number(part) && number(w) => {
                w.push('.');
                w.push_str(part);
            }
            _ => words.push(match part {
                "gpt" => "GPT".into(),
                "swe" => "SWE".into(),
                p => {
                    let mut c = p.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                }
            }),
        }
    }
    if words.is_empty() { "Unknown model".into() } else { words.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_and_rates() {
        assert_eq!(model_label("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_label("claude-sonnet-4-5-20250929"), "Sonnet 4.5");
        assert_eq!(model_label("swe-2"), "SWE 2");
        assert_eq!(rate("claude-opus-4-1").unwrap().input, 15.0);
        assert_eq!(rate("claude-opus-4-6").unwrap().input, 5.0);
        assert!(rate("gpt-9").is_none());
    }
}
