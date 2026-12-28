//! Finds one-time codes in notification text. Runs on this PC only.

const HINTS: &[&str] = &[
    "code",
    "otp",
    "one-time",
    "one time",
    "passcode",
    "verification",
    "verify",
    "login",
    "log in",
    "sign in",
    "sign-in",
    "2fa",
    "código",
    "codigo",
    "senha",
    "verifica",
    "autentica",
    "token",
    "steam guard",
];
/// Before a code in a message that only asks to confirm something.
const ASKS: &[&str] = &["use", "enter", "type", "digite", "insira", "informe"];

fn plausible(tok: &str, steam: bool) -> bool {
    let n = tok.chars().count();
    let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == n {
        return (4..=8).contains(&n) && !(n == 4 && (tok.starts_with("19") || tok.starts_with("20")));
    }
    // Mixed codes: 6-8 characters, 5 from Steam, upper case only, at least one digit.
    (if steam { 5 } else { 6 }..=8).contains(&n) && digits >= 1 && tok.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// Where the word "PIN" stands, but not as a part of another one, as in "opinion".
fn pin(low: &str) -> Option<usize> {
    let joined = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    low.match_indices("pin").map(|m| m.0).find(|&i| !joined(low[..i].chars().next_back()) && !joined(low[i + 3..].chars().next()))
}
/// "Use 482913 to confirm", or six digits on a line of their own. Orders and deliveries are confirmed too, so
/// their numbers alone are not enough.
fn confirms(text: &str) -> Option<String> {
    let six = |t: &str| t.len() == 6 && t.bytes().all(|c| c.is_ascii_digit());
    let bare = |t: &str| t.trim_end_matches(['.', ',', ':', ';', '!']).to_string();
    text.lines().find_map(|l| {
        let words: Vec<String> = l.split_whitespace().map(bare).collect();
        if let [one] = &words[..] {
            return six(one).then(|| one.clone());
        }
        words.windows(2).find(|w| ASKS.contains(&w[0].to_lowercase().as_str()) && six(&w[1])).map(|w| w[1].clone())
    })
}

pub fn find(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    let Some(hint) = HINTS.iter().filter_map(|h| low.find(h)).chain(pin(&low)).min() else {
        return if low.contains("confirm") { confirms(text) } else { None };
    };
    let hint_at = low[..hint].chars().count();
    let steam = low.contains("steam guard");
    let bytes: Vec<char> = text.chars().collect();
    let mut toks: Vec<(usize, String, bool, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let money = s > 1 && bytes[s - 1] == ' ' && matches!(bytes[s - 2], '$' | '€' | '£')
                || s > 0 && matches!(bytes[s - 1], '$' | '€' | '£' | '#' | '.' | ',' | ':' | '/' | '+' | '@')
                || i < bytes.len() && matches!(bytes[i], ':' | '/' | '%' | '@')
                || i + 1 < bytes.len() && matches!(bytes[i], '.' | ',') && bytes[i + 1].is_ascii_digit();
            let bad = money && !(s > 0 && bytes[s - 1] == ':' && (s < 2 || !bytes[s - 2].is_ascii_digit()));
            // Part of a longer number, as in a telephone number.
            let digit = |i: usize| bytes.get(i).is_some_and(|c| c.is_ascii_digit());
            let joined = bytes.get(i) == Some(&'-') && digit(i + 1) || s > 1 && bytes[s - 1] == '-' && digit(s - 2);
            toks.push((s, bytes[s..i].iter().collect(), bad, joined));
        } else {
            i += 1;
        }
    }
    // "482 913" and "482-913" are one code.
    let mut cands: Vec<(usize, String)> = Vec::new();
    for w in toks.windows(2) {
        let d3 = |t: &str| t.len() == 3 && t.bytes().all(|c| c.is_ascii_digit());
        if d3(&w[0].1) && d3(&w[1].1) && w[1].0 == w[0].0 + 4 && !w[0].2 && !w[1].2 {
            cands.push((w[0].0, format!("{}{}", w[0].1, w[1].1)));
        }
    }
    cands.extend(toks.iter().filter(|t| !t.2 && !t.3 && plausible(&t.1, steam)).map(|t| (t.0, t.1.clone())));
    cands.into_iter().min_by_key(|(at, c)| (c.len() != 6, (*at as i64 - hint_at as i64).abs())).map(|c| c.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds() {
        assert_eq!(find("Your login code is 482913").as_deref(), Some("482913"));
        assert_eq!(find("482 913 é seu código de verificação").as_deref(), Some("482913"));
        assert_eq!(find("Verification code: 7KQ2XM").as_deref(), Some("7KQ2XM"));
        assert_eq!(find("Código: 0042. Válido por 10 minutos").as_deref(), Some("0042"));
        assert_eq!(find("Não compartilhe a senha. Sua senha temporária é 739104, use já").as_deref(), Some("739104"));
        assert_eq!(find("G-123456 is your Google verification code").as_deref(), Some("123456"));
        assert_eq!(find("Steam\nSeu código do Steam Guard: 7KQ2X").as_deref(), Some("7KQ2X"));
        assert_eq!(find("Discord\nSeu PIN é 482913").as_deref(), Some("482913"));
        assert_eq!(find("Loja\nUse 482913 para confirmar").as_deref(), Some("482913"));
        assert_eq!(find("Confirm your email\n482913").as_deref(), Some("482913"));
        assert_eq!(find("Confirme seu e-mail\nDigite 482913.").as_deref(), Some("482913"));
    }
    #[test]
    fn ignores() {
        for t in [
            "Meeting at 14:30 in room 204512",
            "Your code review is ready, 2026",
            "Código promocional para compras de 199,99",
            "Use o código BEMVINDO e ganhe R$ 1500 em compras",
            "Dúvidas sobre a senha? Ligue 3003-1234",
            "Login from 192.168.1.10",
            "Order #123456 login to view",
            "Pedido 482913 confirmado",
            "Confirm delivery of order 482913",
            "Your opinion matters: 482913 votes",
            "Shopping list 482913",
            "Your code for room 7KQ2X",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
}
