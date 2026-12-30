//! What a notification says and shows, taken from its original text (XML).

/// The words in it, one entry for each piece of text that is not empty.
pub fn lines(xml: &str) -> Vec<String> {
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<text") {
        rest = &rest[i + 5..];
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(n) = after.find("</text") else { break };
        let words = match after[..n].trim().strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")) {
            Some(t) => t.trim().to_string(),
            None => plain(&after[..n]).trim().to_string(),
        };
        rest = &after[n..];
        if !words.is_empty() {
            // However a file ends its lines, XML has only one way.
            out.push(words.replace("\r\n", "\n"));
        }
    }
    out
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..rest.find('>')?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// What a notification lets one do besides reading it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offers {
    /// What its program is told when the notification itself is clicked.
    pub open: Press,
    /// There is a field to write an answer in.
    pub reply: bool,
    pub buttons: Vec<Button>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    /// In the words of the program.
    pub label: String,
    pub press: Press,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Press {
    pub args: String,
    /// The arguments are a link, and any program can follow it. Otherwise only the sender knows what they mean.
    pub link: bool,
}

/// The buttons that can be pressed for the user. Those that need something typed or chosen first are left out:
/// pressing them without it would send an empty answer.
pub fn offers(xml: &str) -> Offers {
    let press = |tag: &str, args: &str| {
        let (args, kind) = (attr(tag, args).unwrap_or_default(), attr(tag, "activationType").unwrap_or_default());
        match kind.to_ascii_lowercase().as_str() {
            "" | "foreground" | "background" => Some(Press { args, link: false }),
            "protocol" => is_link(&args).then_some(Press { args, link: true }),
            // Those of Windows itself, such as "snooze".
            _ => None,
        }
    };
    let open = tags(xml, "<toast").first().and_then(|t| press(t, "launch")).unwrap_or_default();
    let is = |tag: &str, name: &str, what: &str| attr(tag, name).is_some_and(|v| v.eq_ignore_ascii_case(what));
    let (fields, choices): (Vec<_>, Vec<_>) = tags(xml, "<input").into_iter().partition(|t| is(t, "type", "text"));
    let all = tags(xml, "<action");
    let claimed: Vec<_> = all.iter().filter_map(|t| attr(t, "hint-inputId")).collect();
    // Unless every field names its button, any of them may be the one that sends.
    let clear = choices.is_empty() && fields.iter().all(|f| attr(f, "id").is_some_and(|id| claimed.contains(&id)));
    let buttons = all.iter().filter(|t| clear && attr(t, "hint-inputId").is_none() && !is(t, "placement", "contextMenu"));
    let buttons = buttons.filter_map(|t| {
        let label = attr(t, "content")?.trim().to_string();
        // A name that only the program itself can look up.
        if label.is_empty() || label.starts_with("ms-resource:") {
            return None;
        }
        Some(Button { label, press: press(t, "arguments")? })
    });
    Offers { open, reply: !fields.is_empty(), buttons: buttons.collect() }
}
/// What stands in the tags of that name.
fn tags<'x>(xml: &'x str, name: &str) -> Vec<&'x str> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find(name) {
        rest = &rest[i + name.len()..];
        let Some(end) = end_of_tag(rest) else { break };
        // `<actions>` is not `<action>`.
        if rest.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
            out.push(&rest[..end]);
            rest = &rest[end + 1..];
        }
    }
    out
}
/// `https:…`, `mailto:…` and the like. Never a file, a program, or a place in Explorer.
fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    let known = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    known && !["file", "shell"].iter().any(|n| scheme.eq_ignore_ascii_case(n)) && !s.chars().any(char::is_control)
}
/// The class a package names in its manifest to be told about clicks. `None` if there are several.
pub fn activator(manifest: &str) -> Option<String> {
    let mut all: Vec<_> = tags(manifest, "ToastNotificationActivation").iter().filter_map(|t| attr(t, "ToastActivatorCLSID")).collect();
    all.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    all.pop().filter(|_| all.is_empty())
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x).iter().all(|l| l == "&"), "{x}");
        }
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
    }
    #[test]
    fn knows_what_can_be_pressed() {
        let press = |args: &str, link| Press { args: args.into(), link };
        let button = |label: &str, args: &str, link| Button { label: label.into(), press: press(args, link) };
        // A message: the field belongs to the first button, the second one can be pressed.
        let chat = r#"<toast launch="chat=7&amp;a=1"><visual/><actions><input id="t" type="text"/><action content="Send" arguments="send" hint-inputId="t"/><action content="Mark as read" arguments="read&amp;id=7" activationType="background"/><action content="Mute" arguments="m" placement="contextMenu"/></actions></toast>"#;
        assert_eq!(offers(chat), Offers { open: press("chat=7&a=1", false), reply: true, buttons: vec![button("Mark as read", "read&id=7", false)] });
        // Nobody says which button sends what was typed.
        let vague = r#"<toast><actions><input id="t" type="text"/><action content="Send" arguments="s"/></actions></toast>"#;
        assert_eq!(offers(vague), Offers { reply: true, ..Default::default() });
        // Something has to be chosen first.
        let choice = r#"<toast><actions><input id="t" type="selection"/><action content="Snooze" arguments="s"/></actions></toast>"#;
        assert_eq!(offers(choice), Offers::default());
        let links = r#"<toast launch="https://example.com/?a=1" activationType="protocol"><actions><action content="Go" activationType="protocol" arguments="app:go"/><action content="File" activationType="protocol" arguments="file:///C:/a.exe"/><action content="Program" activationType="protocol" arguments="C:\a.exe"/><action content="Later" activationType="system" arguments="snooze"/><action content="ms-resource:x" arguments="y"/><action content="" arguments="z"/></actions></toast>"#;
        assert_eq!(offers(links), Offers { open: press("https://example.com/?a=1", true), reply: false, buttons: vec![button("Go", "app:go", true)] });
        for x in ["", "<toast", "<action", "<actions><action></actions>", "<input", "<toast launch=\"ą"] {
            assert!(offers(x).buttons.is_empty(), "{x}");
        }
    }
    #[test]
    fn finds_who_is_told() {
        let one = |id: &str| format!(r#"<desktop:ToastNotificationActivation ToastActivatorCLSID="{id}" />"#);
        assert_eq!(activator(&one("a-1")).as_deref(), Some("a-1"));
        assert_eq!(activator(&(one("a-1") + &one("A-1"))).as_deref(), Some("a-1"));
        assert_eq!(activator(&(one("a-1") + &one("b-2"))), None);
        assert_eq!(activator("<Package/>"), None);
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }
}
