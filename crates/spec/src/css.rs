//! CSS text for token values, shared by the renderer and the generator.

use std::fmt::Write;

use serde_json::Value;

use crate::tokens::TokenType;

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
