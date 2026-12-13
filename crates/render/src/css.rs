use std::fmt::Write;

use renderwright_spec::{
    COUNT_PROPS, LAYOUT_PROPS, ResolvedToken, Scalar, TokenGroup, TokenType, token_ref,
};
use serde_json::Value;

pub(crate) const SHELL_NARROW: &str = "@media (max-width:899px){[data-rw-primitive=\"shell\"]{flex-direction:column-reverse}[data-rw-primitive=\"shell\"]>nav{width:auto;flex-direction:row;justify-content:space-around}}\n";

pub(crate) const BASE: &str = "\
*,::before,::after{box-sizing:border-box;margin:0;padding:0}
h1,h2,h3,h4,h5,h6,p{font:inherit}
button,input{font:inherit;color:inherit;background:none;border:0}
a{color:inherit}
img{display:block;max-width:100%}
[data-rw-primitive=\"stack\"],[data-rw-primitive=\"card\"],[data-rw-primitive=\"reveal\"]{display:flex;flex-direction:column}
[data-rw-primitive=\"nav\"]{display:flex;flex-direction:row;align-items:center}
[data-rw-primitive=\"grid\"]{display:grid}
[data-rw-primitive=\"media\"]{--rw_scrim:transparent}
div[data-rw-primitive=\"media\"]{display:grid}
div[data-rw-primitive=\"media\"]>*{grid-area:1/1;min-width:0}
div[data-rw-primitive=\"media\"]>img{width:100%;height:100%;object-fit:cover}
[data-rw-overlay]{display:flex;flex-direction:column;justify-content:flex-end;background:var(--rw_scrim)}
[data-rw-primitive=\"button\"],[data-rw-primitive=\"badge\"]{display:inline-flex;align-items:center;justify-content:center}
[data-rw-primitive=\"button\"]{cursor:pointer;text-decoration:none}
[data-rw-primitive=\"table\"]{width:100%;border-collapse:collapse}
[data-rw-primitive=\"cell\"]{vertical-align:top;text-align:start}
[data-rw-primitive=\"list\"]{display:grid;list-style:none}
[data-rw-primitive=\"item\"]{display:list-item;list-style:disc;margin-left:1.1em}
[data-rw-primitive=\"figure\"]>svg{display:block;width:100%;height:auto}
[hidden]{display:none!important}
[data-rw-primitive=\"shell\"]{display:flex;min-height:100%}
[data-rw-primitive=\"shell\"]>nav{flex-direction:column;align-items:stretch;width:var(--rw_navwidth);flex:none}
[data-rw-main]{flex:1;min-width:0;display:flex;flex-direction:column}
[data-rw-primitive=\"input\"]::placeholder{color:inherit}
[data-rw-primitive=\"slot\"]{display:flex;align-items:center;justify-content:center}
[data-rw-primitive=\"chart\"]>svg{display:block;width:100%;height:100%}
[data-rw-primitive=\"tabs\"]{display:flex;flex-direction:column}
[role=\"tablist\"]{display:flex;overflow:auto}
[data-rw-primitive=\"tablist\"]{flex-direction:row}
[role=\"tab\"]{cursor:pointer}
[data-rw-primitive=\"pre\"]{white-space:pre-wrap;overflow-wrap:anywhere}
[data-rw-primitive=\"details\"]>summary{cursor:pointer}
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
pub fn theme_rule(theme: &TokenGroup) -> String {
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
    let Some(value) = value(token.kind, &token.value) else {
        return Vec::new();
    };
    let name = var_name(&token.path);
    let mut vars = vec![(name.clone(), value)];
    if token.kind == TokenType::Typography {
        let spacing = token
            .value
            .get("letterSpacing")
            .map_or(Some("normal".to_owned()), measure);
        if let Some(spacing) = spacing {
            vars.push((name + LETTER_SPACING, spacing));
        }
    }
    vars
}

fn value(kind: TokenType, v: &Value) -> Option<String> {
    match kind {
        TokenType::Color | TokenType::StrokeStyle => keyword(v),
        TokenType::Dimension | TokenType::Duration => measure(v),
        TokenType::Number => number(v),
        TokenType::FontWeight => font_weight(v),
        TokenType::FontFamily => font_family(v),
        TokenType::CubicBezier => {
            let points: Option<Vec<_>> = v.as_array()?.iter().map(number).collect();
            Some(format!("cubic-bezier({})", points?.join(",")))
        }
        TokenType::Border => Some(format!(
            "{} {} {}",
            measure(v.get("width")?)?,
            keyword(v.get("style")?)?,
            keyword(v.get("color")?)?
        )),
        TokenType::Transition => Some(format!(
            "{} {} {}",
            measure(v.get("duration")?)?,
            value(TokenType::CubicBezier, v.get("timingFunction")?)?,
            measure(v.get("delay")?)?
        )),
        TokenType::Shadow => match v {
            Value::Array(layers) => layers
                .iter()
                .map(shadow)
                .collect::<Option<Vec<_>>>()
                .map(|l| l.join(",")),
            _ => shadow(v),
        },
        TokenType::Gradient => {
            let stops: Option<Vec<_>> = v
                .as_array()?
                .iter()
                .map(|stop| {
                    let position = stop.get("position")?.as_f64()? * 100.0;
                    Some(format!("{} {position}%", keyword(stop.get("color")?)?))
                })
                .collect();
            Some(format!("linear-gradient({})", stops?.join(",")))
        }
        TokenType::Typography => Some(format!(
            "{} {}/{} {}",
            font_weight(v.get("fontWeight")?)?,
            measure(v.get("fontSize")?)?,
            number(v.get("lineHeight")?)?,
            font_family(v.get("fontFamily")?)?
        )),
    }
}

fn shadow(v: &Value) -> Option<String> {
    let inset = if v.get("inset").and_then(Value::as_bool) == Some(true) {
        "inset "
    } else {
        ""
    };
    Some(format!(
        "{inset}{} {} {} {} {}",
        measure(v.get("offsetX")?)?,
        measure(v.get("offsetY")?)?,
        measure(v.get("blur")?)?,
        measure(v.get("spread")?)?,
        keyword(v.get("color")?)?
    ))
}

fn keyword(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'#' | b'-'))
        })
        .map(str::to_owned)
}

fn number(v: &Value) -> Option<String> {
    v.as_number().map(ToString::to_string)
}

fn measure(v: &Value) -> Option<String> {
    let unit = v.get("unit")?.as_str()?;
    if unit == "css" {
        return v.get("value")?.as_str().map(str::to_owned);
    }
    matches!(unit, "px" | "rem" | "ms" | "s")
        .then_some(format!("{}{unit}", number(v.get("value")?)?))
}

fn font_weight(v: &Value) -> Option<String> {
    let Some(name) = v.as_str() else {
        return number(v);
    };
    let weight = match name {
        "thin" | "hairline" => 100,
        "extra-light" | "ultra-light" => 200,
        "light" => 300,
        "normal" | "regular" | "book" => 400,
        "medium" => 500,
        "semi-bold" | "demi-bold" => 600,
        "bold" => 700,
        "extra-bold" | "ultra-bold" => 800,
        "black" | "heavy" => 900,
        "extra-black" | "ultra-black" => 950,
        _ => return None,
    };
    Some(weight.to_string())
}

fn font_family(v: &Value) -> Option<String> {
    match v {
        Value::String(name) => Some(family(name)),
        Value::Array(names) => names
            .iter()
            .map(|n| n.as_str().map(family))
            .collect::<Option<Vec<_>>>()
            .map(|n| n.join(",")),
        _ => None,
    }
}

const GENERIC_FAMILIES: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "-apple-system",
    "BlinkMacSystemFont",
];

/// A font family name: a generic keyword as it is, any other name quoted.
fn family(name: &str) -> String {
    if GENERIC_FAMILIES.contains(&name) {
        name.to_owned()
    } else {
        string(name)
    }
}

/// A quoted CSS string that cannot end the string or the enclosing `<style>`.
pub(crate) fn string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '<' | '>' => write!(out, "\\{:x} ", c as u32).unwrap(),
            c if c.is_control() => write!(out, "\\{:x} ", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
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
            "width" => "width",
            "rule" => "border-bottom",
            "rule_top" => "border-top",
            "rule_left" => "border-left",
            "rule_right" => "border-right",
            "gradient" => "background",
            "padding_top" => "padding-top",
            "padding_left" => "padding-left",
            "padding_bottom" => "padding-bottom",
            "margin_right" => "margin-right",
            "margin_top" => "margin-top",
            "margin_bottom" => "margin-bottom",
            "padding_x" => "padding-inline",
            "padding_y" => "padding-block",
            "maxwidth" => "max-width",
            "height" => "height",
            "minwidth" => "min-width",
            "minheight" => "min-height",
            "maxheight" => "max-height",
            "rowgap" => "row-gap",
            "colgap" => "column-gap",
            "duration" => "transition-duration",
            "navwidth" => "--rw_navwidth",
            "fixed" => {
                return vec![
                    ("flex", format!("0 1 {var}")),
                    ("min-width", "0".to_owned()),
                ];
            }
            "basis" => {
                return vec![
                    ("flex", format!("1 1 {var}")),
                    ("min-width", "0".to_owned()),
                ];
            }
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
    if prop == "center" && matches!(value, Scalar::Str(s) if s == "inline") {
        return vec![
            ("margin-inline", "auto".to_owned()),
            ("width", "100%".to_owned()),
        ];
    }
    let keyword = |key: &str| match value {
        Scalar::Str(s) => LAYOUT_PROPS
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, words)| words.iter().find(|w| **w == s)),
        _ => None,
    };
    match prop {
        "optical" => keyword(prop).map(|w| ("font-optical-sizing", w.to_string())),
        "textwrap" => keyword(prop).map(|w| ("text-wrap", w.to_string())),
        "numerals" => keyword(prop).map(|w| ("font-variant-numeric", w.to_string())),
        "container" => keyword(prop).map(|w| ("container-type", w.to_string())),
        "fit" => keyword(prop).map(|w| ("object-fit", w.to_string())),
        "crop" => keyword(prop).map(|w| ("object-position", w.to_string())),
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
        "textalign" => keyword(prop).map(|w| ("text-align", w.to_string())),
        "clip" => keyword(prop).map(|w| ("overflow", w.to_string())),
        "whitespace" => keyword(prop).map(|w| ("white-space", w.to_string())),
        "display" => keyword(prop).map(|w| ("display", w.to_string())),
        "span" => count(prop, value).map(|n| ("grid-column", format!("span {n}"))),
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
