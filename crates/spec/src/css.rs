//! CSS text for token values and component props, shared by the renderer and the generator.

use std::fmt::Write;

use serde_json::Value;

use crate::model::Scalar;
use crate::tokens::{TokenType, token_ref};
use crate::validate::{COUNT_PROPS, LAYOUT_PROPS};

/// Formats a font family value: a name or a list of names.
pub type Family = fn(&Value) -> Option<String>;

/// The CSS value of a resolved token, `None` when it has no CSS form.
pub fn value(kind: TokenType, v: &Value, family: Family) -> Option<String> {
    match kind {
        TokenType::Color | TokenType::StrokeStyle => keyword(v),
        TokenType::Dimension | TokenType::Duration => measure(v),
        TokenType::Number => number(v),
        TokenType::FontWeight => font_weight(v),
        TokenType::FontFamily => family(v),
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
            value(TokenType::CubicBezier, v.get("timingFunction")?, family)?,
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
                    if !position.is_finite() {
                        return None;
                    }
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
            family(v.get("fontFamily")?)?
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

pub fn number(v: &Value) -> Option<String> {
    v.as_number().map(ToString::to_string)
}

pub fn measure(v: &Value) -> Option<String> {
    let unit = v.get("unit")?.as_str()?;
    matches!(unit, "px" | "rem" | "ms" | "s")
        .then_some(format!("{}{unit}", number(v.get("value")?)?))
}

pub fn font_weight(v: &Value) -> Option<String> {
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

/// Every name quoted, joined with `,`.
pub fn font_family(v: &Value) -> Option<String> {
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
pub fn string(s: &str) -> String {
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
/// `var` names the custom property of a token path, and `spacing` its letter-spacing companion.
pub fn declarations(
    prop: &str,
    value: &Scalar,
    var: impl Fn(&str) -> String,
    spacing: impl Fn(&str) -> String,
) -> Vec<(&'static str, String)> {
    let reference = match value {
        Scalar::Str(s) => token_ref(s),
        _ => None,
    };
    if let Some(path) = reference {
        let used = format!("var({})", var(path));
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
            "width" => "width",
            "track" => {
                let columns = format!("repeat(auto-fit,minmax(min({used},100%),1fr))");
                return vec![("grid-template-columns", columns)];
            }
            "typography" => {
                let letter = format!("var({})", spacing(path));
                return vec![("font", used), ("letter-spacing", letter)];
            }
            "borderLeft" => return vec![("border-left", format!("2px solid {used}"))],
            _ => return Vec::new(),
        };
        return vec![(property, used)];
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
        "decoration" => keyword(prop).map(|w| ("text-decoration", w.to_string())),
        "width" => match value {
            Scalar::Str(s) if s == "auto" => Some(("width", "auto".to_owned())),
            Scalar::Str(s) if s == "full" => Some(("width", "100%".to_owned())),
            _ => None,
        },
        "hidden" => matches!(value, Scalar::Bool(true)).then(|| ("display", "none".to_owned())),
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
pub fn count(prop: &str, value: &Scalar) -> Option<i64> {
    let (_, min, max) = COUNT_PROPS.iter().find(|(k, ..)| *k == prop)?;
    match value {
        Scalar::Int(n) if (min..=max).contains(&n) => Some(*n),
        _ => None,
    }
}
