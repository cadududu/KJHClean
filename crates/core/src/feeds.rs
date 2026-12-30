//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

impl Sky {
    fn wet(self) -> bool {
        matches!(self, Sky::Rain | Sky::Snow | Sky::Storm)
    }
}
/// A chance of rain below this is not shown, and a picture of rain would contradict that.
pub const CHANCE: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky, chance of rain; that of today is of the hours to come.
    pub days: Vec<(Date, f32, f32, Sky, f32)>,
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let now = c["time"].as_str()?;
    let h = &v["hourly"];
    let ahead = || h["time"].as_array().into_iter().flatten().enumerate().filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)));
    let of = |day: &str| ahead().filter(|(_, t)| t.as_str().is_some_and(|t| t.starts_with(day))).map(|(i, _)| i).collect::<Vec<_>>();
    // Nothing at all if nobody knows, which is not the same as no rain.
    let chance = |hours: &[usize]| hours.iter().filter_map(|i| h["precipitation_probability"][*i].as_f64()).map(|p| p as f32).reduce(f32::max);
    // The forecast calls a day, or this moment, after the worst there might be, even if it is one drop in a hundred.
    // Then what most of its hours look like is nearer to the truth.
    let likely = |said: Sky, hours: &[usize]| {
        if !said.wet() || chance(hours).is_none_or(|p| p >= CHANCE) {
            return said;
        }
        let dry: Vec<Sky> = hours.iter().filter_map(|i| Some(sky(h["weather_code"][*i].as_i64()?))).filter(|s| !s.wet()).collect();
        let count = |s: Sky| dry.iter().filter(|d| **d == s).count();
        [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog].into_iter().filter(|s| count(*s) > 0).max_by_key(|s| count(*s)).unwrap_or(said)
    };
    h["time"].as_array()?;
    let hours = ahead()
        .take(24)
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, f(&h["temperature_2m"][i]), sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let (date, hours) = (Date::parse(t.as_str()?)?, of(t.as_str()?));
            let sky = likely(sky(d["weather_code"][i].as_i64()?), &hours);
            Some((date, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky, chance(&hours).unwrap_or(0.0)))
        })
        .collect();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: likely(sky(c["weather_code"].as_i64()?), &ahead().map(|(i, _)| i).take(1).collect::<Vec<_>>()),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
    })
}

/// The corners of a box around a town, south-west and north-east, for `observed`. It is rounded to about ten kilometres,
/// so that nobody learns more than the area.
pub fn around(lat: f64, lon: f64) -> [f64; 4] {
    let tenth = |v: f64| (v * 10.0).round() / 10.0;
    let wide = tenth(0.4 / lat.to_radians().cos().max(0.1));
    let (y, x) = (tenth(lat), tenth(lon));
    [(y - 0.4).max(-90.0), (x - wide).max(-180.0), (y + 0.4).min(90.0), (x + wide).min(180.0)]
}
/// What somebody at an airport nearby really sees in the sky, out of the reports in `json`. A forecast can only guess.
/// `now` is in seconds since 1970, in UTC.
pub fn observed(json: &str, lat: f64, lon: f64, now: i64) -> Option<Sky> {
    /// Kilometres. Farther away it is other weather.
    const NEAR: f64 = 30.0;
    /// They come once an hour, and some minutes late.
    const OLD: i64 = 90 * 60;
    let v: Value = serde_json::from_str(json).ok()?;
    let reports = v.as_array()?.iter().filter_map(|r| {
        let (y, x, at) = (r["lat"].as_f64()?, r["lon"].as_f64()?, r["obsTime"].as_i64()?);
        let far = ((y - lat) * 111.2).hypot((x - lon) * 111.2 * lat.to_radians().cos());
        let fresh = (-600..=OLD).contains(&now.checked_sub(at)?);
        (far <= NEAR && fresh).then_some((far, at, seen(r)?))
    });
    // The nearest one, and the latest of its reports.
    reports.min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|r| r.2)
}
fn seen(report: &Value) -> Option<Sky> {
    let mut wet = None;
    for w in report["wxString"].as_str().unwrap_or("").split_whitespace() {
        // Not here, only in sight.
        if w.starts_with("VC") {
            continue;
        }
        let has = |k: &[&str]| k.iter().any(|k| w.contains(k));
        let s = match w {
            _ if has(&["TS"]) => Sky::Storm,
            _ if has(&["SN", "SG", "PL", "IC"]) => Sky::Snow,
            _ if has(&["RA", "DZ", "SH", "GR", "GS", "UP"]) => Sky::Rain,
            // Not mere patches of it.
            _ if has(&["FG"]) && !has(&["MI", "BC", "PR"]) => Sky::Fog,
            _ => continue,
        };
        let rank = |s: Sky| [Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm].iter().position(|x| *x == s);
        if wet.is_none_or(|x| rank(s) > rank(x)) {
            wet = Some(s);
        }
    }
    wet.or_else(|| match report["cover"].as_str()? {
        "CAVOK" | "CLR" | "SKC" | "NCD" | "NSC" | "FEW" => Some(Sky::Clear),
        "SCT" => Some(Sky::Partly),
        "BKN" | "OVC" | "OVX" => Some(Sky::Cloudy),
        _ => None,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00","2026-12-25T00:00"],"temperature_2m":[4,5,6,3],"weather_code":[3,61,0,0],"precipitation_probability":[90,20,30,70]},
          "daily":{"time":["2026-12-24","2026-12-25","2026-12-26"],"temperature_2m_min":[1,1,1],"temperature_2m_max":[7,7,7],"weather_code":[95,0,0]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 3, 11, Sky::Storm));
        // The rain of this morning is over, and nothing is known of the last day.
        assert_eq!(w.days.iter().map(|d| d.4).collect::<Vec<_>>(), [30.0, 70.0, 0.0]);
        assert!(weather("{}").is_none());
    }
    /// São Paulo, 30 December 2026, 15:48: 36 degrees, not a cloud, and the forecast said it was raining.
    #[test]
    fn no_rain_that_nobody_expects() {
        let say = |chance: &str| {
            weather(&format!(
                r#"{{"current":{{"time":"2026-12-30T15:45","weather_code":80,"is_day":1}},
              "hourly":{{"time":["2026-12-30T14:00","2026-12-30T15:00","2026-12-30T16:00","2026-12-30T17:00"],"weather_code":[61,2,0,2],"precipitation_probability":{chance}}},
              "daily":{{"time":["2026-12-30"],"weather_code":[80]}}}}"#
            ))
            .unwrap()
        };
        let w = say("[60,3,4,5]");
        assert_eq!((w.sky, w.days[0].3), (Sky::Partly, Sky::Partly));
        // Where rain is likely, or nobody says how likely, it stays.
        for chance in ["[0,40,40,40]", "[null,null,null,null]", "[]"] {
            let w = say(chance);
            assert_eq!((w.sky, w.days[0].3), (Sky::Rain, Sky::Rain), "{chance}");
        }
    }
    #[test]
    fn sees_what_the_airport_sees() {
        let now = 1_798_656_480;
        let report = |lat: f64, ago: i64, wx: &str, cover: &str| format!(r#"{{"lat":{lat},"lon":-46.638,"obsTime":{},"wxString":"{wx}","cover":"{cover}"}}"#, now - ago);
        let see = |r: &[String]| observed(&format!("[{}]", r.join(",")), -23.548, -46.636, now);
        let one = |wx: &str, cover: &str| see(&[report(-23.509, 2880, wx, cover)]);
        for (wx, cover, want) in [
            ("", "FEW", Some(Sky::Clear)),
            ("", "CAVOK", Some(Sky::Clear)),
            ("HZ", "SCT", Some(Sky::Partly)),
            ("BR", "OVC", Some(Sky::Cloudy)),
            ("-RA BR", "BKN", Some(Sky::Rain)),
            ("+TSRA", "BKN", Some(Sky::Storm)),
            ("RA TS", "BKN", Some(Sky::Storm)),
            ("-SN", "OVC", Some(Sky::Snow)),
            ("FG", "OVX", Some(Sky::Fog)),
            ("BCFG", "FEW", Some(Sky::Clear)),
            ("VCTS VCSH", "SCT", Some(Sky::Partly)),
            ("", "?", None),
        ] {
            assert_eq!(one(wx, cover), want, "{wx} {cover}");
        }
        // The nearest, then the latest; nothing old and nothing far away.
        assert_eq!(see(&[report(-23.627, 60, "RA", "BKN"), report(-23.509, 3600, "RA", "BKN"), report(-23.509, 60, "", "FEW")]), Some(Sky::Clear));
        assert_eq!(see(&[report(-23.509, 6000, "RA", "BKN"), report(-23.95, 60, "RA", "BKN")]), None);
        assert_eq!((observed("", 0.0, 0.0, now), observed("{}", 0.0, 0.0, now)), (None, None));
    }
    #[test]
    fn asks_only_for_the_area() {
        let near = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(near(around(-23.548, -46.636), [-23.9, -47.0, -23.1, -46.2]));
        assert!(near(around(89.99, 179.99), [89.6, 176.0, 90.0, 180.0]));
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
