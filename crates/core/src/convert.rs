//! Unit conversions typed into Start: `10 km em milhas`, `72 f para c`.
//! Local arithmetic only; no rates, no network, no resident state.

const UNITS: &[(&str, &str, f64)] = &[
    // length, metres
    ("mm", "mm", 0.001),
    ("milímetro", "mm", 0.001),
    ("milímetros", "mm", 0.001),
    ("milimetros", "mm", 0.001),
    ("cm", "cm", 0.01),
    ("centímetro", "cm", 0.01),
    ("centímetros", "cm", 0.01),
    ("centimetros", "cm", 0.01),
    ("m", "m", 1.0),
    ("metro", "m", 1.0),
    ("metros", "m", 1.0),
    ("metre", "m", 1.0),
    ("metres", "m", 1.0),
    ("meter", "m", 1.0),
    ("meters", "m", 1.0),
    ("km", "km", 1_000.0),
    ("quilômetro", "km", 1_000.0),
    ("quilômetros", "km", 1_000.0),
    ("quilometro", "km", 1_000.0),
    ("quilometros", "km", 1_000.0),
    ("in", "in", 0.0254),
    ("polegada", "in", 0.0254),
    ("polegadas", "in", 0.0254),
    ("inch", "in", 0.0254),
    ("inches", "in", 0.0254),
    ("ft", "ft", 0.3048),
    ("pé", "ft", 0.3048),
    ("pés", "ft", 0.3048),
    ("foot", "ft", 0.3048),
    ("feet", "ft", 0.3048),
    ("yd", "yd", 0.9144),
    ("jarda", "yd", 0.9144),
    ("jardas", "yd", 0.9144),
    ("yard", "yd", 0.9144),
    ("yards", "yd", 0.9144),
    ("mi", "mi", 1609.344),
    ("milha", "mi", 1609.344),
    ("milhas", "mi", 1609.344),
    ("mile", "mi", 1609.344),
    ("miles", "mi", 1609.344),
    // mass, kilograms
    ("g", "g", 0.001),
    ("grama", "g", 0.001),
    ("gramas", "g", 0.001),
    ("kg", "kg", 1.0),
    ("quilo", "kg", 1.0),
    ("quilos", "kg", 1.0),
    ("quilograma", "kg", 1.0),
    ("quilogramas", "kg", 1.0),
    ("lb", "lb", 0.45359237),
    ("libra", "lb", 0.45359237),
    ("libras", "lb", 0.45359237),
    ("lbs", "lb", 0.45359237),
    ("pound", "lb", 0.45359237),
    ("pounds", "lb", 0.45359237),
    ("oz", "oz", 0.028349523125),
    ("onça", "oz", 0.028349523125),
    ("onças", "oz", 0.028349523125),
    ("ounce", "oz", 0.028349523125),
    ("ounces", "oz", 0.028349523125),
    // volume, litres
    ("ml", "ml", 0.001),
    ("mililitro", "ml", 0.001),
    ("mililitros", "ml", 0.001),
    ("l", "L", 1.0),
    ("litro", "L", 1.0),
    ("litros", "L", 1.0),
    ("litre", "L", 1.0),
    ("litres", "L", 1.0),
    ("liter", "L", 1.0),
    ("liters", "L", 1.0),
    ("gal", "gal", 3.785411784),
    ("galão", "gal", 3.785411784),
    ("galões", "gal", 3.785411784),
    ("gallon", "gal", 3.785411784),
    ("gallons", "gal", 3.785411784),
    // data, bytes (decimal, as storage is sold)
    ("kb", "KB", 1_000.0),
    ("mb", "MB", 1_000_000.0),
    ("gb", "GB", 1_000_000_000.0),
    ("tb", "TB", 1_000_000_000_000.0),
];

fn family(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "mm" | "cm" | "m" | "km" | "in" | "ft" | "yd" | "mi" => "length",
        "g" | "kg" | "lb" | "oz" => "mass",
        "ml" | "L" | "gal" => "volume",
        "KB" | "MB" | "GB" | "TB" => "data",
        _ => return None,
    })
}

fn unit(name: &str) -> Option<(&'static str, f64)> {
    UNITS.iter().find(|(n, _, _)| *n == name).map(|(_, label, factor)| (*label, *factor))
}

/// Returns `(answer, explanation)`, e.g. `("6,21 mi", "10 km em milhas")`.
pub fn convert(query: &str) -> Option<(String, String)> {
    let q = query.trim().to_lowercase().replace('°', "");
    let mut words: Vec<&str> = q.split_whitespace().collect();
    // "10km" without a space.
    if let Some(at) = words.first().and_then(|w| w.find(char::is_alphabetic)).filter(|at| *at > 0) {
        let (n, u) = words[0].split_at(at);
        words.splice(0..1, [n, u]);
    }
    if words.len() != 4 || !matches!(words[2], "em" | "para" | "pra" | "to" | "in" | "=") {
        return None;
    }
    let value: f64 = words[0].replace(',', ".").parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    // Temperature is affine, not a ratio.
    if matches!(words[1], "c" | "celsius") && matches!(words[3], "f" | "fahrenheit") {
        return Some((format!("{} °F", crate::calc::show(value * 9.0 / 5.0 + 32.0)), query.trim().to_string()));
    }
    if matches!(words[1], "f" | "fahrenheit") && matches!(words[3], "c" | "celsius") {
        return Some((format!("{} °C", crate::calc::show((value - 32.0) * 5.0 / 9.0)), query.trim().to_string()));
    }
    let (from_label, from_factor) = unit(words[1])?;
    let (to_label, to_factor) = unit(words[3])?;
    if family(from_label)? != family(to_label)? {
        return None;
    }
    let answer = value * from_factor / to_factor;
    answer.is_finite().then(|| (format!("{} {to_label}", crate::calc::show(answer)), query.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_common_units() {
        assert_eq!(convert("10 km to miles").unwrap().0, "6,2137119224 mi");
        assert_eq!(convert("72 f in c").unwrap().0, "22,2222222222 °C");
        assert_eq!(convert("100 c to f").unwrap().0, "212 °F");
        assert_eq!(convert("1 gb to mb").unwrap().0, "1000 MB");
        assert_eq!(convert("10km em milhas").unwrap().0, "6,2137119224 mi");
        assert_eq!(convert("2,5 quilos para gramas").unwrap().0, "2500 g");
        assert!(convert("10 km to kg").is_none());
        assert!(convert("hello world").is_none());
    }
}
