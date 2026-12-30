//! Readings for user-defined metric widgets.
//!
//! Account widgets are a long tail. Reimplementing every private API
//! inside the shell would bloat it and require storing other services' keys.
//! Instead, a widget names one JSON file or HTTPS address and one path in it
//! (`sales.today`, `data.0.value`). Any small script or public/read-only API
//! can supply the number; the program only reads and displays it.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub name: String,
    pub value: String,
    pub unit: String,
    pub link: String,
    /// Local/UTC seconds when this reading was fetched, as supplied by caller.
    pub at: i64,
    pub ok: bool,
}

/// Extract `path` from JSON and format it for a pill-sized display.
/// Path segments are object keys or array indexes separated by dots.
/// An empty path means the document itself.
pub fn extract(json: &str, path: &str) -> Option<String> {
    if json.len() > 1_000_000 {
        return None;
    }
    let v: Value = serde_json::from_str(json).ok()?;
    let mut cur = &v;
    for part in path.split('.').map(str::trim).filter(|p| !p.is_empty()) {
        cur = match cur {
            Value::Object(map) => map.get(part)?,
            Value::Array(items) => items.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    format_value(cur)
}

fn format_value(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Bool(b) => if *b { crate::i18n::tr("Yes") } else { crate::i18n::tr("No") }.to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                group(i)
            } else if let Some(u) = n.as_u64() {
                group(u as i128)
            } else {
                let x = n.as_f64()?;
                if !x.is_finite() {
                    return None;
                }
                let decimals = if x.abs() >= 100.0 {
                    0
                } else if x.abs() >= 10.0 {
                    1
                } else {
                    2
                };
                let raw = format!("{x:.decimals$}");
                // Only zeros after the point say nothing.
                let (whole, frac) = raw.split_once('.').unwrap_or((&raw, ""));
                let frac = frac.trim_end_matches('0');
                let digits = whole.trim_start_matches('-');
                let zero = digits == "0" && frac.is_empty();
                let sign = if whole.starts_with('-') && !zero { "-" } else { "" };
                format!("{sign}{}{}{frac}", group_digits(digits), if frac.is_empty() { "" } else { "," })
            }
        }
        _ => return None,
    };
    (!s.is_empty()).then(|| s.chars().take(48).collect())
}

fn group(n: impl Into<i128>) -> String {
    let n = n.into();
    format!("{}{}", if n < 0 { "-" } else { "" }, group_digits(&n.unsigned_abs().to_string()))
}
fn group_digits(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_nested_and_array_values() {
        let json = r#"{"sales":{"today":12345},"data":[{"value":98.6}],"ok":true,"name":"  Ready  "}"#;
        assert_eq!(extract(json, "sales.today").as_deref(), Some("12.345"));
        assert_eq!(extract(json, "data.0.value").as_deref(), Some("98,6"));
        assert_eq!(extract(json, "ok").as_deref(), Some("Sim"));
        assert_eq!(extract(json, "name").as_deref(), Some("Ready"));
        for (n, s) in [("120.0", "120"), ("100.4", "100"), ("-0.5", "-0,5"), ("-0.001", "0"), ("-1234.5", "-1.234"), ("0.0", "0"), ("10.0", "10"), ("-42", "-42")] {
            assert_eq!(extract(n, "").as_deref(), Some(s), "{n}");
        }
        assert_eq!(extract("42", "").as_deref(), Some("42"));
    }

    #[test]
    fn rejects_missing_and_unshowable_values() {
        assert!(extract(r#"{"a":{"b":1}}"#, "a.c").is_none());
        assert!(extract(r#"{"a":[1]}"#, "a.x").is_none());
        assert!(extract(r#"{"a":{"b":1}}"#, "a").is_none());
        assert!(extract("not json", "a").is_none());
    }
}
