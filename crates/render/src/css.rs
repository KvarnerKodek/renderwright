use std::fmt::Write;

pub(crate) use renderwright_spec::css::string;
use renderwright_spec::{
    COUNT_PROPS, LAYOUT_PROPS, ResolvedToken, Scalar, TokenGroup, TokenType, css, token_ref,
};

pub(crate) const BASE: &str = "\
*,::before,::after{box-sizing:border-box;margin:0;padding:0}
h1,h2,h3,h4,h5,h6,p{font:inherit}
button,input{font:inherit;color:inherit;background:none;border:0}
a{color:inherit}
img{display:block;max-width:100%}
[data-rw-primitive=\"stack\"],[data-rw-primitive=\"card\"]{display:flex;flex-direction:column}
[data-rw-primitive=\"nav\"]{display:flex;flex-direction:row;align-items:center}
[data-rw-primitive=\"grid\"]{display:grid}
[data-rw-primitive=\"media\"]{--rw_scrim:transparent}
div[data-rw-primitive=\"media\"]{display:grid}
div[data-rw-primitive=\"media\"]>*{grid-area:1/1;min-width:0}
div[data-rw-primitive=\"media\"]>img{width:100%;height:100%;object-fit:cover}
[data-rw-overlay]{display:flex;flex-direction:column;justify-content:flex-end;background:var(--rw_scrim)}
[data-rw-primitive=\"button\"],[data-rw-primitive=\"badge\"]{display:inline-flex;align-items:center;justify-content:center}
[data-rw-primitive=\"button\"]{cursor:pointer;text-decoration:none}
";

const LETTER_SPACING: &str = "\\.\\$letterSpacing";

/// The custom property holding the token at `path`.
pub(crate) fn var_name(path: &str) -> String {
    let mut out = String::from("--rw-");
    for (i, seg) in path.split('.').enumerate() {
        if i > 0 {
            out.push_str("\\.");
        }
        for c in seg.chars() {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || !c.is_ascii() {
                out.push(c);
            } else if c.is_ascii_graphic() && !matches!(c, '<' | '>') {
                out.push('\\');
                out.push(c);
            } else {
                write!(out, "\\{:x} ", c as u32).unwrap();
            }
        }
    }
    out
}

/// `:root` declaring one custom property per token of the theme.
pub(crate) fn theme_rule(theme: &TokenGroup) -> String {
    let mut out = String::from(":root{");
    for token in theme.resolved() {
        for (name, value) in token_vars(&token) {
            write!(out, "{name}:{value};").unwrap();
        }
    }
    if out.ends_with(';') {
        out.pop();
    }
    out.push('}');
    out
}

fn token_vars(token: &ResolvedToken) -> Vec<(String, String)> {
    let Some(value) = css::value(token.kind, &token.value, css::font_family) else {
        return Vec::new();
    };
    let name = var_name(&token.path);
    let mut vars = vec![(name.clone(), value)];
    if token.kind == TokenType::Typography {
        let spacing = token
            .value
            .get("letterSpacing")
            .map_or(Some("normal".to_owned()), css::measure);
        if let Some(spacing) = spacing {
            vars.push((name + LETTER_SPACING, spacing));
        }
    }
    vars
}

/// The CSS declarations a property produces; props that are not styling produce none.
pub(crate) fn declarations(prop: &str, value: &Scalar) -> Vec<(&'static str, String)> {
    let reference = match value {
        Scalar::Str(s) => token_ref(s),
        _ => None,
    };
    if let Some(path) = reference {
        let var = format!("var({})", var_name(path));
        let property = match prop {
            "color" => "color",
            "background" => "background",
            "padding" => "padding",
            "margin" => "margin",
            "gap" => "gap",
            "radius" => "border-radius",
            "shadow" => "box-shadow",
            "border" => "border",
            "opacity" => "opacity",
            "scrim" => "--rw_scrim",
            "track" => {
                let columns = format!("repeat(auto-fit,minmax(min({var},100%),1fr))");
                return vec![("grid-template-columns", columns)];
            }
            "typography" => {
                let spacing = format!("var({}{LETTER_SPACING})", var_name(path));
                return vec![("font", var), ("letter-spacing", spacing)];
            }
            _ => return Vec::new(),
        };
        return vec![(property, var)];
    }
    let keyword = |key: &str| match value {
        Scalar::Str(s) => LAYOUT_PROPS
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, words)| words.iter().find(|w| **w == s)),
        _ => None,
    };
    match prop {
        "direction" => keyword(prop).map(|w| ("flex-direction", w.to_string())),
        "align" => keyword(prop).map(|w| ("align-items", w.to_string())),
        "justify" => keyword(prop).map(|w| {
            let w = match *w {
                "between" | "around" | "evenly" => format!("space-{w}"),
                w => w.to_owned(),
            };
            ("justify-content", w)
        }),
        "wrap" => keyword(prop).map(|w| ("flex-wrap", w.to_string())),
        "case" => keyword(prop).map(|w| ("text-transform", w.to_string())),
        "columns" => count(prop, value).map(|n| {
            (
                "grid-template-columns",
                format!("repeat({n},minmax(0,1fr))"),
            )
        }),
        _ => None,
    }
    .into_iter()
    .collect()
}

/// A whole-number prop within its range in COUNT_PROPS.
pub(crate) fn count(prop: &str, value: &Scalar) -> Option<i64> {
    let (_, min, max) = COUNT_PROPS.iter().find(|(k, ..)| *k == prop)?;
    match value {
        Scalar::Int(n) if (min..=max).contains(&n) => Some(*n),
        _ => None,
    }
}

pub(crate) fn block<'a>(decls: impl IntoIterator<Item = &'a (&'static str, String)>) -> String {
    decls
        .into_iter()
        .map(|(p, v)| format!("{p}:{v}"))
        .collect::<Vec<_>>()
        .join(";")
}
