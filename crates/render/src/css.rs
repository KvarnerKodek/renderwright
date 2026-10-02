use std::fmt::Write;

use renderwright_spec::{
    COUNT_PROPS, LAYOUT_PROPS, ResolvedToken, Scalar, TokenGroup, TokenType, token_ref,
};
use serde_json::Value;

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
[data-rw-primitive=\"icon\"]{display:inline-flex;width:1em;height:1em;overflow:visible}
";

const LETTER_SPACING: &str = "\\.\\$letterSpacing";
const FONT_SIZE: &str = "\\.\\$fontSize";
/// The font size's bare number (no unit), so `fluid` can scale a `cqi` length by it: dividing
/// one length by another to get that number is not supported in `calc()`.
const FONT_SIZE_NUMBER: &str = "\\.\\$fontSizeNumber";
/// Smallest fraction of a token's size a `fluid` element shrinks to.
const FLUID_MIN_FRACTION: f64 = 0.3;
/// Container width, in px, at which a `fluid` element reaches its token's full size.
const FLUID_TARGET_WIDTH: f64 = 1400.0;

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
            vars.push((name.clone() + LETTER_SPACING, spacing));
        }
        if let Some(size) = token.value.get("fontSize").and_then(measure) {
            vars.push((name.clone() + FONT_SIZE, size));
        }
        if let Some(n) = token
            .value
            .get("fontSize")
            .and_then(|v| v.get("value"))
            .and_then(number)
        {
            vars.push((name + FONT_SIZE_NUMBER, n));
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
        Value::String(name) => Some(string(name)),
        Value::Array(names) => names
            .iter()
            .map(|n| n.as_str().map(string))
            .collect::<Option<Vec<_>>>()
            .map(|n| n.join(",")),
        _ => None,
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
            "scrim" => "--rw_scrim",
            "track" => {
                let columns = format!("repeat(auto-fit,minmax(min({var},100%),1fr))");
                return vec![("grid-template-columns", columns)];
            }
            "typography" => {
                let spacing = format!("var({}{LETTER_SPACING})", var_name(path));
                return vec![("font", var), ("letter-spacing", spacing)];
            }
            "fluid" => {
                let spacing = format!("var({}{LETTER_SPACING})", var_name(path));
                let size = format!("var({}{FONT_SIZE})", var_name(path));
                let size_number = format!("var({}{FONT_SIZE_NUMBER})", var_name(path));
                // Reaches the token's full size at a FLUID_TARGET_WIDTH-wide container, growing
                // from a FLUID_MIN_FRACTION floor. `size_number * slope` is a plain number (`calc`
                // cannot divide one length by another to get it back from `size`), so multiplying
                // it by `1cqi` scales the added length with the token regardless of its own
                // magnitude (a flat `Ncqi` addend would reach 1.0 at a different width for every
                // token size).
                let slope = (1.0 - FLUID_MIN_FRACTION) * 100.0 / FLUID_TARGET_WIDTH;
                let fluid = format!(
                    "clamp(calc({size} * {FLUID_MIN_FRACTION}), \
                     calc({size} * {FLUID_MIN_FRACTION} + {size_number} * {slope} * 1cqi), {size})"
                );
                return vec![
                    ("font", var),
                    ("letter-spacing", spacing),
                    ("font-size", fluid),
                ];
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
        "container" => matches!(value, Scalar::Bool(true))
            .then(|| ("container-type", "inline-size".to_owned())),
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
