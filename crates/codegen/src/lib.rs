//! Generates Mantine styling from a design spec.

use std::collections::HashSet;
use std::fmt::Write;
use std::path::Path;

use indexmap::IndexMap;
use renderwright_spec::css::{self, declarations, font_weight, measure, number};
use renderwright_spec::{
    Props, ResolvedToken, Spec, TokenGroup, TokenNode, TokenType, load, stamp,
};
use serde_json::Value;

pub const THEME_FILE: &str = "theme.generated.ts";
pub const TOKENS_FILE: &str = "tokens.generated.css";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Spec(#[from] renderwright_spec::Error),
    #[error("{0}")]
    Invalid(String),
}

fn invalid<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(message.into()))
}

/// The two generated files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub theme: String,
    pub tokens: String,
}

/// The Mantine theme and CSS variables for the spec in `dir`, with each component's rules
/// unless `components` is false.
pub fn mantine(dir: &Path, components: bool) -> Result<Generated, Error> {
    let spec = load(dir)?;
    let mut names: Vec<_> = spec.themes.keys().map(String::as_str).collect();
    names.sort_unstable();
    if names != ["dark", "light"] {
        return invalid(format!(
            "themes must be exactly light and dark, found {}",
            names.join(", ")
        ));
    }
    let light = spec.theme("light").expect("a listed theme");
    let dark = spec.theme("dark").expect("a listed theme");
    let generated = theme(&spec, &light, &dark)?;
    let from_dark = theme(&spec, &dark, &light)?;
    if generated != from_dark {
        let at = generated
            .lines()
            .zip(from_dark.lines())
            .find(|(l, d)| l != d)
            .map_or("", |(l, _)| l.trim());
        return invalid(format!(
            "the Mantine theme differs between light and dark at `{at}`"
        ));
    }
    let stamp = stamp(dir)?;
    Ok(Generated {
        theme: format!("// sha256:{stamp}\n{generated}"),
        tokens: format!(
            "/* sha256:{stamp} */\n{}",
            tokens(&spec, &light, &dark, components)?
        ),
    })
}

type Resolved = IndexMap<String, ResolvedToken>;

fn resolved(theme: &TokenGroup) -> Resolved {
    theme
        .resolved()
        .into_iter()
        .map(|t| (t.path.clone(), t))
        .collect()
}

fn group<'a>(root: &'a TokenGroup, path: &str) -> Option<&'a TokenGroup> {
    path.split('.')
        .try_fold(root, |g, seg| match g.children.get(seg)? {
            TokenNode::Group(child) => Some(child),
            TokenNode::Token(_) => None,
        })
}

/// `n` as it stands, when it is a CSS identifier, or else as a quoted string.
fn ident_or_string(n: &str) -> String {
    let bare = n.strip_prefix('-').unwrap_or(n);
    if bare.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        n.to_owned()
    } else {
        css::string(n)
    }
}

/// A font family as CSS, quoting only names that are not CSS identifiers.
fn family(v: &Value) -> Option<String> {
    let names = match v {
        Value::String(name) => vec![name.as_str()],
        Value::Array(names) => names.iter().map(Value::as_str).collect::<Option<_>>()?,
        _ => return None,
    };
    Some(
        names
            .into_iter()
            .map(ident_or_string)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn ts_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if c.is_control() => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn ts_key(k: &str) -> String {
    let identifier = k != "__proto__"
        && k.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '$'))
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'));
    if identifier {
        k.to_owned()
    } else {
        ts_string(k)
    }
}

fn ts_object<'a>(entries: impl IntoIterator<Item = (&'a str, String)>) -> String {
    let entries: Vec<_> = entries
        .into_iter()
        .map(|(k, v)| format!("{}: {v}", ts_key(k)))
        .collect();
    if entries.is_empty() {
        "{}".to_owned()
    } else {
        format!("{{ {} }}", entries.join(", "))
    }
}

fn literal(v: &Value) -> String {
    match v {
        Value::String(s) => ts_string(s),
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(literal).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(map) => ts_object(map.iter().map(|(k, v)| (k.as_str(), literal(v)))),
        other => other.to_string(),
    }
}

/// The colour palettes: groups under `color` whose keys are all digits, each ten shades `0`-`9`.
fn palettes(
    light: &TokenGroup,
    dark: &Resolved,
    tokens: &Resolved,
) -> Result<Vec<(String, Vec<String>)>, Error> {
    let Some(color) = group(light, "color") else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for (name, node) in &color.children {
        let TokenNode::Group(shades) = node else {
            continue;
        };
        if shades.children.is_empty()
            || !shades
                .children
                .keys()
                .all(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        let paths: Vec<_> = (0..10).map(|i| format!("color.{name}.{i}")).collect();
        let values: Option<Vec<_>> = paths
            .iter()
            .map(|p| {
                let t = tokens.get(p).filter(|t| t.kind == TokenType::Color)?;
                t.value.as_str().map(str::to_owned)
            })
            .collect();
        match values {
            Some(values) if shades.children.len() == 10 => {
                if paths
                    .iter()
                    .any(|p| dark.get(p).map(|t| &t.value) != tokens.get(p).map(|t| &t.value))
                {
                    return invalid(format!(
                        "palette color.{name} differs between light and dark"
                    ));
                }
                out.push((name.clone(), values));
            }
            _ => {
                return invalid(format!(
                    "palette color.{name} must be ten colour tokens 0-9"
                ));
            }
        }
    }
    Ok(out)
}

/// The `name: value` entries of a flat group of tokens, each formatted by `format`.
fn sizes(
    light: &TokenGroup,
    tokens: &Resolved,
    path: &str,
    format: impl Fn(&ResolvedToken) -> Option<String>,
) -> Result<Option<Vec<(String, String)>>, Error> {
    let Some(g) = group(light, path) else {
        return Ok(None);
    };
    g.children
        .keys()
        .map(|key| {
            let at = format!("{path}.{key}");
            match tokens.get(&at).and_then(&format) {
                Some(v) => Ok((key.clone(), v)),
                None => invalid(format!("{at} must be a token with a value for Mantine")),
            }
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

fn theme(spec: &Spec, light: &TokenGroup, dark: &TokenGroup) -> Result<String, Error> {
    let tokens = resolved(light);
    let mut lines: Vec<String> = vec![];
    let mut line = |key: &str, value: String| lines.push(format!("  {key}: {value},"));

    let palettes = palettes(light, &resolved(dark), &tokens)?;
    if !palettes.is_empty() {
        let rows: String = palettes
            .iter()
            .map(|(name, shades)| {
                let shades: Vec<_> = shades.iter().map(|s| ts_string(s)).collect();
                format!("    {}: [{}],\n", ts_key(name), shades.join(", "))
            })
            .collect();
        line("colors", format!("{{\n{rows}  }}"));
    }
    let extension = |key: &str| {
        light
            .extensions
            .as_ref()
            .and_then(|e| e.get("mantine"))
            .and_then(|m| m.get(key))
            .map(literal)
    };
    for key in ["primaryColor", "primaryShade"] {
        if let Some(v) = extension(key) {
            line(key, v);
        }
    }
    for (key, path) in [
        ("fontFamily", "font.family.sans"),
        ("fontFamilyMonospace", "font.family.mono"),
    ] {
        if let Some(v) = tokens
            .get(path)
            .filter(|t| t.kind == TokenType::FontFamily)
            .and_then(|t| family(&t.value))
        {
            line(key, ts_string(&v));
        }
    }
    if let Some(headings) = group(light, "font.heading") {
        let mut families = HashSet::new();
        let mut rows = String::new();
        for key in headings.children.keys() {
            let at = format!("font.heading.{key}");
            let Some(v) = tokens
                .get(&at)
                .filter(|t| t.kind == TokenType::Typography)
                .map(|t| &t.value)
            else {
                return invalid(format!("{at} must be a typography token"));
            };
            let field = |f: &str, fmt: fn(&Value) -> Option<String>| v.get(f).and_then(fmt);
            let (Some(size), Some(weight), Some(height), Some(fam)) = (
                field("fontSize", measure),
                field("fontWeight", font_weight),
                field("lineHeight", number),
                field("fontFamily", family),
            ) else {
                return invalid(format!("{at} has no CSS form"));
            };
            families.insert(fam.clone());
            let entries = [
                ("fontSize", size),
                ("fontWeight", weight),
                ("lineHeight", height),
            ];
            let entries = entries.into_iter().map(|(k, v)| (k, ts_string(&v)));
            writeln!(rows, "      {}: {},", ts_key(key), ts_object(entries)).unwrap();
            if families.len() > 1 {
                return invalid("font.heading tokens must share one fontFamily");
            }
        }
        let fam = families.into_iter().next().map_or(String::new(), |f| {
            format!("    fontFamily: {},\n", ts_string(&f))
        });
        line(
            "headings",
            format!("{{\n{fam}    sizes: {{\n{rows}    }},\n  }}"),
        );
    }
    if let Some(v) = extension("defaultRadius") {
        line("defaultRadius", v);
    }
    for (key, path) in [
        ("radius", "radius"),
        ("spacing", "spacing"),
        ("shadows", "shadow"),
    ] {
        let entries = sizes(light, &tokens, path, |t| {
            css::value(t.kind, &t.value, family)
        })?;
        if let Some(entries) = entries {
            line(
                key,
                ts_object(entries.iter().map(|(k, v)| (k.as_str(), ts_string(v)))),
            );
        }
    }
    if !spec.breakpoints.is_empty() {
        let entries = spec.breakpoints.iter().map(|(name, bp)| {
            (
                name.as_str(),
                ts_string(&format!("{}em", f64::from(bp.width) / 16.0)),
            )
        });
        line("breakpoints", ts_object(entries));
    }
    let mut imports = vec!["createTheme".to_owned()];
    let mut components = String::new();
    for c in spec.components.values().filter_map(|c| c.mantine.as_ref()) {
        let name = &c.component;
        if imports.contains(name) {
            return invalid(format!("more than one component names Mantine's {name}"));
        }
        imports.push(name.clone());
        let props = ts_object(
            c.default_props
                .iter()
                .map(|(k, v)| (k.as_str(), literal(v))),
        );
        writeln!(
            components,
            "    {name}: {name}.extend({{ defaultProps: {props} }}),"
        )
        .unwrap();
    }
    if !components.is_empty() {
        line("components", format!("{{\n{components}  }}"));
    }
    imports.sort();
    Ok(format!(
        "import {{ {} }} from '@mantine/core'\n\nexport const generatedTheme = createTheme({{\n{}\n}})\n",
        imports.join(", "),
        lines.join("\n")
    ))
}

fn valid_prefix(prefix: &str) -> Result<(), Error> {
    if prefix.is_empty()
        || !prefix.starts_with(|c: char| c.is_ascii_alphanumeric())
        || !prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    {
        return invalid(format!(
            "spec name `{prefix}` must start with an ASCII letter or digit and use only [A-Za-z0-9_-]"
        ));
    }
    Ok(())
}

/// The custom property of a token path, or an error for a segment CSS cannot name plainly.
fn var_name(prefix: &str, path: &str) -> Result<String, Error> {
    valid_prefix(prefix)?;
    for seg in path.split('.') {
        if seg.is_empty()
            || !seg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        {
            return invalid(format!(
                "token path {path} has a segment outside [A-Za-z0-9_-]"
            ));
        }
    }
    Ok(format!("--{prefix}-{}", path.replace('.', "-")))
}

const LETTER_SPACING: &str = "-letter-spacing";

fn vars(prefix: &str, theme: &TokenGroup) -> Result<IndexMap<String, String>, Error> {
    let mut out = IndexMap::new();
    for token in theme.resolved() {
        let Some(value) = css::value(token.kind, &token.value, family) else {
            return invalid(format!("{} has no CSS value", token.path));
        };
        let name = var_name(prefix, &token.path)?;
        let mut entries = vec![(name.clone(), value)];
        if token.kind == TokenType::Typography {
            let spacing = token
                .value
                .get("letterSpacing")
                .map_or(Some("normal".to_owned()), measure);
            let Some(spacing) = spacing else {
                return invalid(format!("{} has no CSS letter spacing", token.path));
            };
            entries.push((name + LETTER_SPACING, spacing));
        }
        for (name, value) in entries {
            if out.insert(name.clone(), value).is_some() {
                return invalid(format!("two tokens map to {name}"));
            }
        }
    }
    Ok(out)
}

fn rule<'a>(selector: &str, decls: impl IntoIterator<Item = &'a (String, String)>) -> String {
    let body: String = decls
        .into_iter()
        .map(|(p, v)| format!("  {p}: {v};\n"))
        .collect();
    format!("{selector} {{\n{body}}}\n")
}

fn tokens(
    spec: &Spec,
    light: &TokenGroup,
    dark: &TokenGroup,
    components: bool,
) -> Result<String, Error> {
    let prefix = &spec.name;
    valid_prefix(prefix)?;
    let root = vars(prefix, light)?;
    let dark: Vec<_> = vars(prefix, dark)?
        .into_iter()
        .filter(|(name, value)| root.get(name) != Some(value))
        .collect();
    let root_entries: Vec<_> = root.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let mut rules = vec![rule(":root", &root_entries)];
    if !dark.is_empty() {
        rules.push(rule("[data-mantine-color-scheme=dark]", &dark));
    }
    let decls = |props: &Props| -> Result<Vec<(String, String)>, Error> {
        let mut out = Vec::new();
        for (prop, value) in props {
            if let renderwright_spec::Scalar::Str(s) = value
                && let Some(path) = renderwright_spec::token_ref(s)
            {
                let name = var_name(prefix, path)?;
                if !root.contains_key(&name) {
                    return invalid(format!("component references undeclared token `{path}`"));
                }
            }
            let var = |p: &str| format!("--{prefix}-{}", p.replace('.', "-"));
            for (p, v) in declarations(prop, value, var, |p| var(p) + LETTER_SPACING) {
                out.push((p.to_owned(), v));
            }
        }
        Ok(out)
    };
    for (name, c) in spec.components.iter().filter(|_| components) {
        let base = format!(".{prefix}-{name}");
        let layers = std::iter::once((base.clone(), &c.props))
            .chain(
                c.variants
                    .iter()
                    .map(|(v, p)| (format!("{base}[data-variant={}]", ident_or_string(v)), p)),
            )
            .chain(
                c.states
                    .iter()
                    .map(|(s, p)| (format!("{base}[data-state={}]", ident_or_string(s)), p)),
            )
            .chain(c.variant_states.iter().flat_map(|(v, states)| {
                let base = &base;
                states.iter().map(move |(s, p)| {
                    let (v, s) = (ident_or_string(v), ident_or_string(s));
                    (format!("{base}[data-variant={v}][data-state={s}]"), p)
                })
            }));
        for (selector, props) in layers {
            let decls = decls(props)?;
            if !decls.is_empty() {
                rules.push(rule(&selector, &decls));
            }
        }
    }
    Ok(rules.join("\n"))
}
