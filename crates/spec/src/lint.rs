use crate::model::Spec;

/// Where a spec bypasses its tokens or repeats its base: raw colours in its SVG assets and font sizes in SVGs
/// without a viewBox (with one, sizes are in drawing units),
/// overrides that look the same as what they replace, and tokens redefined with the base value.
pub fn lint(spec: &Spec, base: Option<&Spec>) -> Vec<String> {
    let mut out = Vec::new();
    for (name, bytes) in &spec.assets {
        if !name.ends_with(".svg") || spec.origin.assets.contains(name) {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        let colours = raw_colours(&text);
        if let Some(first) = colours.first() {
            out.push(format!(
                "{name}: {} raw colours such as `{first}`, use var(--rw-color\\.<token>)",
                colours.len()
            ));
        }
        let sizes = if text.contains("viewBox") { Vec::new() } else { raw_font_sizes(&text) };
        if let Some(first) = sizes.first() {
            out.push(format!(
                "{name}: {} raw font sizes such as `{first}`, use a typography token on the node",
                sizes.len()
            ));
        }
    }
    let Some(base) = base else { return out };
    for name in &spec.overrides.components {
        if let (Some(a), Some(b)) = (spec.components.get(name), base.components.get(name))
            && a == b
        {
            out.push(format!("component/{name}: overrides the base with the same look, remove the override"));
        }
    }
    for name in &spec.overrides.screens {
        if let (Some(a), Some(b)) = (spec.screens.get(name), base.screens.get(name))
            && a == b
        {
            out.push(format!("screen/{name}: overrides the base with the same content, remove the override"));
        }
    }
    for name in &spec.overrides.breakpoints {
        if let (Some(a), Some(b)) = (spec.breakpoints.get(name), base.breakpoints.get(name))
            && a == b
        {
            out.push(format!("breakpoint/{name}: overrides the base with the same size, remove the override"));
        }
    }
    for (theme, own) in &spec.origin.themes {
        let Some(below) = base.themes.get(theme) else { continue };
        let below = below.resolved();
        for token in own.resolved() {
            if below.iter().any(|b| b.path == token.path && b.value == token.value) {
                out.push(format!("theme/{theme}: `{}` repeats the base value, remove it", token.path));
            }
        }
    }
    out
}

fn raw_colours(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !text.is_char_boundary(i) {
            i += 1;
        } else if bytes[i] == b'#' {
            let hex: String = text[i + 1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .collect();
            let next = text[i + 1 + hex.len()..].chars().next();
            let boundary = !next.is_some_and(|c| c.is_ascii_alphanumeric());
            if matches!(hex.len(), 3 | 4 | 6 | 8) && boundary {
                out.push(format!("#{hex}"));
            }
            i += 1 + hex.len();
        } else if text[i..].starts_with("rgb(") || text[i..].starts_with("rgba(") || text[i..].starts_with("hsl(") {
            out.push(text[i..].chars().take_while(|c| *c != ')').collect::<String>() + ")");
            i += 4;
        } else {
            i += 1;
        }
    }
    out
}

fn raw_font_sizes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["font-size=\"", "font-size:"] {
        let mut rest = text;
        while let Some(at) = rest.find(key) {
            let after = &rest[at + key.len()..];
            let value: String = after
                .chars()
                .take_while(|c| !matches!(c, '"' | ';' | '}'))
                .collect();
            if !value.contains("var(") {
                out.push(format!("{}{}", key.trim_end_matches('"'), value.trim()));
            }
            rest = after;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_raw_colours_and_sizes_but_not_token_variables() {
        let svg = "<svg><path fill=\"#0a7f93\" stroke=\"var(--rw-color\\.ink)\"/><text font-size=\"11\" style=\"font-size:12px\"/><g fill=\"rgb(1,2,3)\"/><use href=\"#a\"/></svg>";
        assert_eq!(raw_colours(svg), ["#0a7f93", "rgb(1,2,3)"]);
        assert_eq!(raw_font_sizes(svg).len(), 2);
        assert!(raw_colours("<a href=\"#top\">").is_empty());
    }

    #[test]
    fn scans_text_with_multibyte_characters() {
        assert_eq!(raw_colours("<text>0.34 \u{b7} baseline</text><path fill=\"#bdb2ec\"/>"), ["#bdb2ec"]);
    }
}
