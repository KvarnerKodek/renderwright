use crate::model::{Node, Scalar, Spec};
use serde_json::Value;

const TEXT_PROPS: &[&str] = &["alt", "label", "placeholder", "title"];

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
        let sizes = if text.contains("viewBox") {
            Vec::new()
        } else {
            raw_font_sizes(&text)
        };
        if let Some(first) = sizes.first() {
            out.push(format!(
                "{name}: {} raw font sizes such as `{first}`, use a typography token on the node",
                sizes.len()
            ));
        }
    }
    out.extend(locale_lint(spec));
    let Some(base) = base else { return out };
    for name in &spec.overrides.components {
        if let (Some(a), Some(b)) = (spec.components.get(name), base.components.get(name))
            && a == b
        {
            out.push(format!(
                "component/{name}: overrides the base with the same look, remove the override"
            ));
        }
    }
    for name in &spec.overrides.screens {
        if let (Some(a), Some(b)) = (spec.screens.get(name), base.screens.get(name))
            && a == b
        {
            out.push(format!(
                "screen/{name}: overrides the base with the same content, remove the override"
            ));
        }
    }
    for name in &spec.overrides.breakpoints {
        if let (Some(a), Some(b)) = (spec.breakpoints.get(name), base.breakpoints.get(name))
            && a == b
        {
            out.push(format!(
                "breakpoint/{name}: overrides the base with the same size, remove the override"
            ));
        }
    }
    for (theme, own) in &spec.origin.themes {
        let Some(below) = base.themes.get(theme) else {
            continue;
        };
        let below = below.resolved();
        for token in own.resolved() {
            if below
                .iter()
                .any(|b| b.path == token.path && b.value == token.value)
            {
                out.push(format!(
                    "theme/{theme}: `{}` repeats the base value, remove it",
                    token.path
                ));
            }
        }
    }
    out
}

fn keys(value: &Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => map.iter().for_each(|(k, v)| keys(v, &join(prefix, k), out)),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .for_each(|(i, v)| keys(v, &join(prefix, &i.to_string()), out)),
        _ => out.push(prefix.to_owned()),
    }
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    }
}

fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        match rest[start..].find("}}") {
            Some(end) => rest = &rest[start + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn raw_texts(node: &Node, at: &str, out: &mut Vec<String>) {
    let mut texts: Vec<&str> = node.text.iter().map(String::as_str).collect();
    for key in TEXT_PROPS {
        if let Some(Scalar::Str(s)) = node.props.get(*key) {
            texts.push(s);
        }
    }
    for text in texts {
        if bare(text).chars().any(char::is_alphabetic) {
            out.push(format!(
                "{at}: raw text `{text}`, move it to strings/<locale>.yaml"
            ));
        }
    }
    for child in &node.children {
        raw_texts(child, at, out);
    }
}

/// Where the locales disagree on keys and where a screen or component holds text outside the strings.
fn locale_lint(spec: &Spec) -> Vec<String> {
    let mut out = Vec::new();
    if spec.strings.is_empty() {
        return out;
    }
    let sets: Vec<(&String, Vec<String>)> = spec
        .strings
        .iter()
        .map(|(locale, value)| {
            let mut found = Vec::new();
            keys(value, "", &mut found);
            (locale, found)
        })
        .collect();
    for (locale, own) in &sets {
        for (other, theirs) in &sets {
            for key in theirs.iter().filter(|k| !own.contains(k)) {
                out.push(format!(
                    "strings/{locale}: missing `{key}` defined in {other}"
                ));
            }
        }
    }
    for (name, screen) in &spec.screens {
        if spec.origin.screens.contains(name) {
            continue;
        }
        let at = format!("screen/{name}");
        if bare(&screen.title).chars().any(char::is_alphabetic) {
            out.push(format!(
                "{at}: raw title `{}`, move it to strings/<locale>.yaml",
                screen.title
            ));
        }
        screen.body.iter().for_each(|n| raw_texts(n, &at, &mut out));
    }
    for (name, component) in &spec.components {
        if spec.origin.components.contains(name) {
            continue;
        }
        let at = format!("component/{name}");
        component
            .children
            .iter()
            .for_each(|n| raw_texts(n, &at, &mut out));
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
        } else if text[i..].starts_with("rgb(")
            || text[i..].starts_with("rgba(")
            || text[i..].starts_with("hsl(")
        {
            out.push(
                text[i..]
                    .chars()
                    .take_while(|c| *c != ')')
                    .collect::<String>()
                    + ")",
            );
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
        assert_eq!(
            raw_colours("<text>0.34 \u{b7} baseline</text><path fill=\"#bdb2ec\"/>"),
            ["#bdb2ec"]
        );
    }
}
