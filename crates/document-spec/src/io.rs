use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Serialize;
use serde::de::DeserializeOwned;

use serde_path_to_error::Segment;

use crate::diagnostic::{Diagnostic, expected, from_serde, join};
use crate::model::{Manifest, Origin, Spec, names_not_in};
use crate::tokens::{TokenGroup, group_from_value};
use crate::validate::validate;

pub const MANIFEST: &str = "spec.yaml";
pub const ASSETS: &str = "assets";
pub const FIXTURES: &str = "fixtures";
pub const STRINGS: &str = "strings";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Encode { path: PathBuf, message: String },
    #[error("{}", lines(.0))]
    Invalid(Vec<Diagnostic>),
}

fn lines(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn theme_path(name: &str) -> PathBuf {
    Path::new("tokens").join(format!("{name}.tokens.json"))
}

pub fn component_path(name: &str) -> PathBuf {
    Path::new("components").join(format!("{name}.yaml"))
}

pub fn screen_path(name: &str) -> PathBuf {
    Path::new("screens").join(format!("{name}.yaml"))
}

/// Reads and validates a spec; any structural or semantic problem is an [`Error::Invalid`].
pub fn load(dir: &Path) -> Result<Spec, Error> {
    let spec = read(dir)?;
    let diagnostics = validate(&spec);
    if diagnostics.is_empty() {
        Ok(spec)
    } else {
        Err(Error::Invalid(diagnostics))
    }
}

/// Reads a spec checking only its structure, with the specs it extends merged in.
pub fn read(dir: &Path) -> Result<Spec, Error> {
    read_chain(dir, &mut Vec::new())
}

const MAX_DEPTH: usize = 8;

fn read_chain(dir: &Path, chain: &mut Vec<PathBuf>) -> Result<Spec, Error> {
    let manifest = read_manifest(dir)?;
    let own = Spec {
        name: manifest.name.clone(),
        extends: manifest.extends.clone(),
        overrides: manifest.overrides.clone(),
        breakpoints: manifest.breakpoints.clone(),
        themes: read_all(&manifest.themes, |n| read_tokens(dir, &theme_path(n)))?,
        page: manifest.page.clone(),
        components: read_all(&manifest.components, |n| read_yaml(dir, &component_path(n)))?,
        screens: read_all(&manifest.screens, |n| read_yaml(dir, &screen_path(n)))?,
        assets: read_assets(dir)?,
        fixtures: read_fixtures(dir)?,
        strings: read_strings(dir)?,
        locale: None,
        origin: Default::default(),
    };
    if manifest.extends.is_empty() {
        return Ok(own);
    }
    let here = dir.canonicalize().map_err(|source| Error::Io {
        path: dir.to_owned(),
        source,
    })?;
    if chain.contains(&here) || chain.len() >= MAX_DEPTH {
        return Err(invalid(
            Path::new(MANIFEST),
            "extends".to_owned(),
            expected("specs that do not extend each other", "a cycle"),
        ));
    }
    chain.push(here);
    let mut bases = Vec::new();
    for (i, name) in manifest.extends.iter().enumerate() {
        let base = locate(dir, name).ok_or_else(|| {
            invalid(
                Path::new(MANIFEST),
                format!("extends[{i}]"),
                expected(
                    "a spec directory or the name of one under design-systems/",
                    format!("`{name}`"),
                ),
            )
        })?;
        bases.push(read_chain(&base, chain)?);
    }
    chain.pop();
    merge(manifest, own, bases)
}

/// The directory of a base: a path from `dir`, or a name found under `design-systems/` above it.
fn locate(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if name.starts_with('.') || name.starts_with('/') {
        return direct.join(MANIFEST).is_file().then_some(direct);
    }
    let from = dir.canonicalize().ok()?;
    let mut roots: Vec<PathBuf> = std::env::var_os("RENDERWRIGHT_DESIGN_SYSTEMS")
        .map(|p| vec![PathBuf::from(p)])
        .unwrap_or_default();
    roots.extend(from.ancestors().map(|a| a.join("design-systems")));
    roots
        .into_iter()
        .map(|r| r.join(name))
        .find(|c| c.join(MANIFEST).is_file())
}

/// The specs a spec extends laid over each other, without the spec itself; `None` when it extends none.
pub fn read_base(dir: &Path) -> Result<Option<Spec>, Error> {
    let manifest = read_manifest(dir)?;
    if manifest.extends.is_empty() {
        return Ok(None);
    }
    let mut chain = vec![dir.canonicalize().map_err(|source| Error::Io {
        path: dir.to_owned(),
        source,
    })?];
    let mut bases = Vec::new();
    for (i, name) in manifest.extends.iter().enumerate() {
        let at = locate(dir, name).ok_or_else(|| {
            invalid(
                Path::new(MANIFEST),
                format!("extends[{i}]"),
                expected(
                    "a spec directory or the name of one under design-systems/",
                    format!("`{name}`"),
                ),
            )
        })?;
        bases.push(read_chain(&at, &mut chain)?);
    }
    Ok(Some(layer(&manifest.name, bases)))
}

fn layer(name: &str, bases: Vec<Spec>) -> Spec {
    let mut base = Spec {
        name: name.to_owned(),
        extends: Vec::new(),
        overrides: Default::default(),
        breakpoints: IndexMap::new(),
        themes: IndexMap::new(),
        page: None,
        components: IndexMap::new(),
        screens: IndexMap::new(),
        assets: IndexMap::new(),
        fixtures: IndexMap::new(),
        strings: IndexMap::new(),
        locale: None,
        origin: Default::default(),
    };
    for b in bases {
        base.breakpoints.extend(b.breakpoints);
        for (name, theme) in b.themes {
            let theme = match base.themes.get(&name) {
                Some(below) => below.merged(&theme),
                None => theme,
            };
            base.themes.insert(name, theme);
        }
        base.page = b.page.or(base.page);
        base.components.extend(b.components);
        base.screens.extend(b.screens);
        base.assets.extend(b.assets);
        base.fixtures.extend(b.fixtures);
        merge_strings(&mut base.strings, b.strings);
    }
    base
}

fn merge_strings(
    into: &mut IndexMap<String, serde_json::Value>,
    from: IndexMap<String, serde_json::Value>,
) {
    for (locale, value) in from {
        match into.get_mut(&locale) {
            Some(below) => deep_merge(below, value),
            None => {
                into.insert(locale, value);
            }
        }
    }
}

fn deep_merge(into: &mut serde_json::Value, from: serde_json::Value) {
    match (into, from) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for (k, v) in b {
                match a.get_mut(&k) {
                    Some(below) => deep_merge(below, v),
                    None => {
                        a.insert(k, v);
                    }
                }
            }
        }
        (into, from) => *into = from,
    }
}

fn merge(manifest: Manifest, own: Spec, bases: Vec<Spec>) -> Result<Spec, Error> {
    let base = layer(&own.name, bases);
    let mut diagnostics = Vec::new();
    overrides_of(
        "components",
        &manifest.components,
        &manifest.overrides.components,
        |n| base.components.contains_key(n),
        &mut diagnostics,
    );
    overrides_of(
        "screens",
        &manifest.screens,
        &manifest.overrides.screens,
        |n| base.screens.contains_key(n),
        &mut diagnostics,
    );
    let own_breakpoints: Vec<String> = own.breakpoints.keys().cloned().collect();
    overrides_of(
        "breakpoints",
        &own_breakpoints,
        &manifest.overrides.breakpoints,
        |n| base.breakpoints.contains_key(n),
        &mut diagnostics,
    );
    if !diagnostics.is_empty() {
        return Err(Error::Invalid(diagnostics));
    }
    let origin = Origin {
        components: names_not_in(&base.components, &manifest.components),
        screens: names_not_in(&base.screens, &manifest.screens),
        breakpoints: names_not_in(&base.breakpoints, &own_breakpoints),
        assets: base
            .assets
            .keys()
            .filter(|k| !own.assets.contains_key(*k))
            .cloned()
            .collect(),
        fixtures: base
            .fixtures
            .keys()
            .filter(|k| !own.fixtures.contains_key(*k))
            .cloned()
            .collect(),
        strings: base
            .strings
            .keys()
            .filter(|k| !own.strings.contains_key(*k))
            .cloned()
            .collect(),
        themes: own.themes.clone(),
    };
    let mut spec = base;
    for (name, theme) in own.themes {
        let theme = match spec.themes.get(&name) {
            Some(below) => below.merged(&theme),
            None => theme,
        };
        spec.themes.insert(name, theme);
    }
    spec.breakpoints.extend(own.breakpoints);
    spec.components.extend(own.components);
    spec.screens.extend(own.screens);
    spec.assets.extend(own.assets);
    spec.fixtures.extend(own.fixtures);
    merge_strings(&mut spec.strings, own.strings);
    spec.page = own.page.or(spec.page);
    spec.extends = own.extends;
    spec.overrides = own.overrides;
    spec.origin = origin;
    Ok(spec)
}

/// Reports a name defined in a base without an `overrides` entry, and an `overrides` entry that
/// names nothing in a base or nothing this spec defines.
fn overrides_of(
    kind: &str,
    defined: &[String],
    overrides: &[String],
    in_base: impl Fn(&str) -> bool,
    out: &mut Vec<Diagnostic>,
) {
    for (i, name) in defined.iter().enumerate() {
        if in_base(name) && !overrides.contains(name) {
            out.push(Diagnostic {
                file: PathBuf::from(MANIFEST),
                path: format!("{kind}[{i}]"),
                message: expected(
                    format!("a name no base defines, or listed under overrides.{kind}"),
                    format!("`{name}`"),
                ),
            });
        }
    }
    for (i, name) in overrides.iter().enumerate() {
        let problem = if !in_base(name) {
            Some("a name defined by a base")
        } else if !defined.contains(name) {
            Some("a name this spec defines")
        } else {
            None
        };
        if let Some(want) = problem {
            out.push(Diagnostic {
                file: PathBuf::from(MANIFEST),
                path: format!("overrides.{kind}[{i}]"),
                message: expected(want, format!("`{name}`")),
            });
        }
    }
}

/// Every `.json` file under `fixtures/`, by its `/`-separated path from `dir`.
fn read_fixtures(dir: &Path) -> Result<IndexMap<String, serde_json::Value>, Error> {
    let mut out = IndexMap::new();
    let root = dir.join(FIXTURES);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(out);
    };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    for path in paths {
        let name = format!(
            "{FIXTURES}/{}",
            path.file_name().expect("a file").to_string_lossy()
        );
        let text = read_file(&path)?;
        let value = serde_json::from_str(&text).map_err(|e| {
            invalid(
                Path::new(&name),
                format!("{}:{}", e.line(), e.column()),
                from_serde(&e.to_string()),
            )
        })?;
        out.insert(name, value);
    }
    Ok(out)
}

/// Every `strings/<locale>.yaml`, by locale.
fn read_strings(dir: &Path) -> Result<IndexMap<String, serde_json::Value>, Error> {
    let mut out = IndexMap::new();
    let Ok(entries) = fs::read_dir(dir.join(STRINGS)) else {
        return Ok(out);
    };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .collect();
    paths.sort();
    for path in paths {
        let locale = path
            .file_stem()
            .expect("a file")
            .to_string_lossy()
            .into_owned();
        let value = read_yaml(dir, &Path::new(STRINGS).join(format!("{locale}.yaml")))?;
        out.insert(locale, value);
    }
    Ok(out)
}

/// Every file under `assets/` of the spec directory, by its `/`-separated path from `dir`.
fn read_assets(dir: &Path) -> Result<IndexMap<String, Vec<u8>>, Error> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), Error> {
        let io = |source| Error::Io {
            path: dir.to_owned(),
            source,
        };
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io(e)),
        };
        for entry in entries {
            let path = entry.map_err(io)?.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else {
                let name = path
                    .strip_prefix(root)
                    .expect("a file under the root")
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((name, fs::read(&path).map_err(io)?));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, &dir.join(ASSETS), &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(files.into_iter().collect())
}

/// Reads only `spec.yaml`, which names every other file of the spec.
pub fn read_manifest(dir: &Path) -> Result<Manifest, Error> {
    let manifest: Manifest = read_yaml(dir, Path::new(MANIFEST))?;
    check_manifest(&manifest)?;
    Ok(manifest)
}

/// Builds a spec from its JSON form checking only its structure, as [`read`] does for a directory.
pub fn from_value(value: serde_json::Value) -> Result<Spec, Error> {
    let spec: Spec = serde_path_to_error::deserialize(value).map_err(|e| {
        let mut segments = e.path().iter().map(|s| match s {
            Segment::Map { key } => key.clone(),
            other => other.to_string(),
        });
        let first = segments.next();
        let (file, skip) = match (first.as_deref(), segments.next()) {
            (Some("themes"), Some(name)) => (theme_path(&name), 2),
            (Some("components"), Some(name)) => (component_path(&name), 2),
            (Some("screens"), Some(name)) => (screen_path(&name), 2),
            _ => (PathBuf::from(MANIFEST), 0),
        };
        let mut path = String::new();
        for segment in e.path().iter().skip(skip) {
            match segment {
                Segment::Seq { index } => path.push_str(&format!("[{index}]")),
                Segment::Map { key } => path = join(&path, key),
                _ => {}
            }
        }
        let message = e.inner().to_string();
        let message = match message.split_once(": ") {
            Some((inner, rest)) if !inner.contains(char::is_whitespace) && skip == 2 => {
                if !inner.is_empty() {
                    path = join(&path, inner);
                }
                rest.to_owned()
            }
            _ => from_serde(&message),
        };
        invalid(&file, path, message)
    })?;
    check_manifest(&Manifest::from(&spec))?;
    Ok(spec)
}

pub fn save(spec: &Spec, dir: &Path) -> Result<(), Error> {
    let manifest = Manifest::from(spec);
    check_manifest(&manifest)?;
    let manifest_path = dir.join(MANIFEST);
    write(&manifest_path, to_yaml(&manifest_path, &manifest)?)?;
    let mut written = HashSet::new();
    let themes = if spec.extends.is_empty() {
        &spec.themes
    } else {
        &spec.origin.themes
    };
    for (name, tokens) in themes {
        let path = dir.join(theme_path(name));
        write(&path, to_json(&path, tokens)?)?;
        written.insert(path);
    }
    for (name, component) in &spec.components {
        if spec.origin.components.contains(name) {
            continue;
        }
        let path = dir.join(component_path(name));
        write(&path, to_yaml(&path, component)?)?;
        written.insert(path);
    }
    for (name, screen) in &spec.screens {
        if spec.origin.screens.contains(name) {
            continue;
        }
        let path = dir.join(screen_path(name));
        write(&path, to_yaml(&path, screen)?)?;
        written.insert(path);
    }
    for (name, bytes) in &spec.assets {
        if !spec.origin.assets.contains(name) {
            write_bytes(&dir.join(name), bytes)?;
        }
    }
    for (name, value) in &spec.fixtures {
        if !spec.origin.fixtures.contains(name) {
            let path = dir.join(name);
            write(&path, to_json(&path, value)?)?;
        }
    }
    for (locale, value) in &spec.strings {
        if !spec.origin.strings.contains(locale) {
            let path = dir.join(STRINGS).join(format!("{locale}.yaml"));
            write(&path, to_yaml(&path, value)?)?;
        }
    }
    remove_stale(dir, &written)
}

fn remove_stale(dir: &Path, written: &HashSet<PathBuf>) -> Result<(), Error> {
    for (sub, suffix) in [
        ("tokens", ".tokens.json"),
        ("components", ".yaml"),
        ("screens", ".yaml"),
    ] {
        let sub = dir.join(sub);
        let io = |source| Error::Io {
            path: sub.clone(),
            source,
        };
        let entries = match fs::read_dir(&sub) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(io(e)),
        };
        for entry in entries {
            let path = entry.map_err(io)?.path();
            let ours = path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(suffix));
            if ours && !written.contains(&path) {
                fs::remove_file(&path).map_err(|source| Error::Io {
                    path: path.clone(),
                    source,
                })?;
            }
        }
    }
    Ok(())
}

fn check_manifest(manifest: &Manifest) -> Result<(), Error> {
    let mut diagnostics = vec![];
    for (list, names) in [
        ("themes", &manifest.themes),
        ("components", &manifest.components),
        ("screens", &manifest.screens),
    ] {
        let mut seen = HashSet::new();
        for (i, name) in names.iter().enumerate() {
            let valid = name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
            if !valid || !seen.insert(name) {
                diagnostics.push(Diagnostic {
                    file: PathBuf::from(MANIFEST),
                    path: format!("{list}[{i}]"),
                    message: expected(
                        "a unique name of [a-z0-9_-] starting with a letter or digit",
                        format!("`{name}`"),
                    ),
                });
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(diagnostics))
    }
}

fn read_all<T>(
    names: &[String],
    read: impl Fn(&str) -> Result<T, Error>,
) -> Result<IndexMap<String, T>, Error> {
    names.iter().map(|n| Ok((n.clone(), read(n)?))).collect()
}

fn read_file(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}

fn read_yaml<T: DeserializeOwned>(dir: &Path, file: &Path) -> Result<T, Error> {
    let text = read_file(&dir.join(file))?;
    serde_path_to_error::deserialize(serde_yaml_ng::Deserializer::from_str(&text)).map_err(|e| {
        let path = e.path().to_string();
        let location = e.inner().location();
        let path = match (path.as_str(), location) {
            (".", Some(l)) => format!("{}:{}", l.line(), l.column()),
            (".", None) => String::new(),
            _ => path,
        };
        invalid(file, path, from_serde(&e.inner().to_string()))
    })
}

fn read_tokens(dir: &Path, file: &Path) -> Result<TokenGroup, Error> {
    let text = read_file(&dir.join(file))?;
    let value = serde_json::from_str(&text).map_err(|e| {
        invalid(
            file,
            format!("{}:{}", e.line(), e.column()),
            from_serde(&e.to_string()),
        )
    })?;
    group_from_value(value).map_err(|(path, message)| invalid(file, path, message))
}

fn invalid(file: &Path, path: String, message: String) -> Error {
    Error::Invalid(vec![Diagnostic {
        file: file.to_owned(),
        path,
        message,
    }])
}

fn to_yaml<T: Serialize>(path: &Path, value: &T) -> Result<String, Error> {
    serde_yaml_ng::to_string(value).map_err(|e| Error::Encode {
        path: path.to_owned(),
        message: e.to_string(),
    })
}

fn to_json<T: Serialize>(path: &Path, value: &T) -> Result<String, Error> {
    let mut json = serde_json::to_string_pretty(value).map_err(|e| Error::Encode {
        path: path.to_owned(),
        message: e.to_string(),
    })?;
    json.push('\n');
    Ok(json)
}

fn write(path: &Path, contents: String) -> Result<(), Error> {
    write_bytes(path, contents.as_bytes())
}

fn write_bytes(path: &Path, contents: &[u8]) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    fs::write(path, contents).map_err(io)
}
