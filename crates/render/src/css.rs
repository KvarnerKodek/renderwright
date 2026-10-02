use std::fmt::Write;

pub(crate) use renderwright_spec::css::{count, string};
use renderwright_spec::{ResolvedToken, Scalar, TokenGroup, TokenType, css};

pub(crate) const BASE: &str = "\
*,::before,::after{box-sizing:border-box;margin:0;padding:0}
h1,h2,h3,h4,h5,h6,p{font:inherit}
button,input,select,textarea{font:inherit;color:inherit;background:none;border:0}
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
table{border-collapse:collapse;width:100%}
th,td{text-align:start;vertical-align:top}
[data-rw-primitive=\"tabs\"]{display:flex;flex-direction:row}
[data-rw-primitive=\"tab\"]{cursor:pointer}
[data-rw-primitive=\"tab\"][aria-selected=\"true\"]{box-shadow:inset 0 -2px currentColor}
pre{font-family:ui-monospace,monospace;white-space:pre;overflow-x:auto}
code{font:inherit}
[data-rw-primitive=\"icon\"]{display:inline-flex;flex:none}
[data-rw-primitive=\"icon\"]>svg{width:1em;height:1em}
textarea{resize:vertical}
label{display:inline-flex;align-items:center;gap:.5em}
label>input{flex:none;width:1em;height:1em;accent-color:currentColor}
input[role=\"switch\"]{appearance:none;width:2em;border-radius:1em;box-shadow:inset 0 0 0 1px currentColor;background:radial-gradient(circle at .5em,currentColor .3em,transparent .32em)}
input[role=\"switch\"][checked]{background:radial-gradient(circle at 1.5em,Canvas .3em,currentColor .32em)}
[disabled],label:has(>[disabled]){cursor:not-allowed}
[data-rw-primitive=\"modal\"]{--rw_scrim:rgb(0 0 0/.5);position:fixed;z-index:1;inset:0;margin:auto;width:fit-content;height:fit-content;max-width:calc(100% - 2em);display:flex;flex-direction:column;outline:100vmax solid var(--rw_scrim)}
[data-rw-primitive=\"progress\"]{position:relative;overflow:hidden;background:color-mix(in srgb,currentColor 20%,transparent);height:.5em}
[data-rw-fill]{position:absolute;inset:0 auto 0 0;background:currentColor}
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

/// The CSS declarations a property produces, over the renderer's custom properties.
pub(crate) fn declarations(prop: &str, value: &Scalar) -> Vec<(&'static str, String)> {
    css::declarations(prop, value, var_name, |path| {
        var_name(path) + LETTER_SPACING
    })
}

pub(crate) fn block<'a>(decls: impl IntoIterator<Item = &'a (&'static str, String)>) -> String {
    decls
        .into_iter()
        .map(|(p, v)| format!("{p}:{v}"))
        .collect::<Vec<_>>()
        .join(";")
}
