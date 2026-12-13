use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use indexmap::IndexMap;
use serde::Serialize;
use serde::de::DeserializeOwned;

use serde_path_to_error::Segment;
use sha2::{Digest, Sha256};

use crate::diagnostic::{Diagnostic, expected, from_serde, join};
use crate::model::{Base, Manifest, Spec};
use crate::tokens::{TokenGroup, group_from_value, layer};
use crate::validate::validate;

pub const MANIFEST: &str = "spec.yaml";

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

/// Reads a spec checking only its structure, for specs that are not yet valid.
pub fn read(dir: &Path) -> Result<Spec, Error> {
    let manifest = read_manifest(dir)?;
    let base = match manifest.base {
        Some(name) => Some(Base {
            tokens: read_tokens(dir, &theme_path(&name))?,
            name,
        }),
        None => None,
    };
    let spec = Spec {
        name: manifest.name,
        breakpoints: manifest.breakpoints,
        base,
        themes: read_all(&manifest.themes, |n| read_tokens(dir, &theme_path(n)))?,
        page: manifest.page,
        components: read_all(&manifest.components, |n| read_yaml(dir, &component_path(n)))?,
        screens: read_all(&manifest.screens, |n| read_yaml(dir, &screen_path(n)))?,
    };
    check_layers(&spec)?;
    Ok(spec)
}

/// The spec's files relative to `dir`, sorted by path: `spec.yaml` and every file it names.
pub fn inputs(manifest: &Manifest) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::iter::once(PathBuf::from(MANIFEST))
        .chain(
            manifest
                .base
                .iter()
                .chain(&manifest.themes)
                .map(|n| theme_path(n)),
        )
        .chain(manifest.components.iter().map(|n| component_path(n)))
        .chain(manifest.screens.iter().map(|n| screen_path(n)))
        .collect();
    files.sort_by(|a, b| {
        a.as_os_str()
            .as_encoded_bytes()
            .cmp(b.as_os_str().as_encoded_bytes())
    });
    files
}

/// The `sha256:` stamp of generated output: the SHA-256 of each of the spec's [`inputs`], fed
/// as `<relpath>\n<byte length>\n<bytes>`, as lowercase hex.
pub fn stamp(dir: &Path) -> Result<String, Error> {
    let mut hasher = Sha256::new();
    for file in inputs(&read_manifest(dir)?) {
        let bytes = fs::read(dir.join(&file)).map_err(|source| Error::Io {
            path: dir.join(&file),
            source,
        })?;
        let relpath = file.to_str().expect("manifest names are ASCII");
        hasher.update(format!("{relpath}\n{}\n", bytes.len()));
        hasher.update(&bytes);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn check_layers(spec: &Spec) -> Result<(), Error> {
    let Some(base) = &spec.base else {
        return Ok(());
    };
    let diagnostics: Vec<_> = spec
        .themes
        .iter()
        .flat_map(|(name, own)| {
            let mut conflicts = vec![];
            layer(&base.tokens, own, "", &mut conflicts);
            conflicts.into_iter().map(|path| Diagnostic {
                file: theme_path(name),
                path,
                message: expected(
                    format!("the same token-or-group shape as base `{}`", base.name),
                    "a token where the base has a group, or a group where it has a token",
                ),
            })
        })
        .collect();
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(diagnostics))
    }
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
    check_layers(&spec)?;
    Ok(spec)
}

pub fn save(spec: &Spec, dir: &Path) -> Result<(), Error> {
    let manifest = Manifest::from(spec);
    check_manifest(&manifest)?;
    reject_symlink_dir(dir)?;
    for sub in ["tokens", "components", "screens"] {
        reject_symlink_dir(&dir.join(sub))?;
    }
    let manifest_path = dir.join(MANIFEST);
    write(&manifest_path, to_yaml(&manifest_path, &manifest)?)?;
    let mut written = HashSet::new();
    let base = spec.base.iter().map(|b| (&b.name, &b.tokens));
    for (name, tokens) in base.chain(&spec.themes) {
        let path = dir.join(theme_path(name));
        write(&path, to_json(&path, tokens)?)?;
        written.insert(path);
    }
    for (name, component) in &spec.components {
        let path = dir.join(component_path(name));
        write(&path, to_yaml(&path, component)?)?;
        written.insert(path);
    }
    for (name, screen) in &spec.screens {
        let path = dir.join(screen_path(name));
        write(&path, to_yaml(&path, screen)?)?;
        written.insert(path);
    }
    remove_stale(dir, &written)
}

fn reject_symlink_dir(path: &Path) -> Result<(), Error> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_symlink()
    {
        return Err(Error::Io {
            path: path.to_owned(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "refusing to follow symlinked spec directory",
            ),
        });
    }
    Ok(())
}

fn remove_stale(dir: &Path, written: &HashSet<PathBuf>) -> Result<(), Error> {
    for (sub, suffix) in [
        ("tokens", ".tokens.json"),
        ("components", ".yaml"),
        ("screens", ".yaml"),
    ] {
        let sub = dir.join(sub);
        reject_symlink_dir(&sub)?;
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
            let is_regular = fs::symlink_metadata(&path).is_ok_and(|m| m.is_file());
            let ours = is_regular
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
            if !valid_name(name) || !seen.insert(name) {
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
    if let Some(base) = &manifest.base
        && (!valid_name(base) || manifest.themes.contains(base))
    {
        diagnostics.push(Diagnostic {
            file: PathBuf::from(MANIFEST),
            path: "base".into(),
            message: expected(
                "a name of [a-z0-9_-] starting with a letter or digit, not listed in themes",
                format!("`{base}`"),
            ),
        });
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(diagnostics))
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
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

/// How long after a file's mtime a matching mtime and length still might hide a same-length
/// edit, on filesystems whose timestamps are this coarse.
const RACY: Duration = Duration::from_secs(2);

/// Files kept parsed at once; caching one more forgets the one least recently used.
const MAX_CACHE_FILES: usize = 4096;

struct CacheEntry {
    mtime: SystemTime,
    len: u64,
    ino: u64,
    ctime: i64,
    checked: SystemTime,
    text: String,
    value: Box<dyn Any + Send + Sync>,
    parses: u64,
    used: u64,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, CacheEntry>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, CacheEntry>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The next tick of the cache's own clock, so entries can be ordered by last use.
fn tick() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Inserts `entry`, forgetting the least recently used file first if that would hold more
/// than [`MAX_CACHE_FILES`] at once.
fn insert(canonical: PathBuf, entry: CacheEntry) {
    let mut cache = cache().lock().unwrap_or_else(|e| {
        let mut guard = e.into_inner();
        guard.clear();
        guard
    });
    cache.insert(canonical, entry);
    if cache.len() > MAX_CACHE_FILES
        && let Some(oldest) = cache
            .iter()
            .min_by_key(|(_, entry)| entry.used)
            .map(|(path, _)| path.clone())
    {
        cache.remove(&oldest);
    }
}

/// How many times this process has read and parsed `path` (as opposed to served it
/// from cache) since startup; for tests that check the cache is actually used. Only built
/// for tests: no caller outside them reads it.
#[cfg(feature = "test-util")]
pub fn parses_of(path: &Path) -> u64 {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&canonical)
        .map_or(0, |entry| entry.parses)
}

/// Reads and parses `path` through `parse`, reusing a cached, already-parsed value of type
/// `T` when the file's mtime, length, inode and ctime have not changed since the last call in
/// this process, or, while the mtime is too recent to trust, when its text has not changed.
/// Inode and ctime catch a file replaced in place (e.g. `cp -p`) with the same mtime and length
/// as the one cached, which would otherwise serve the old file's stale parse.
fn cached<T, F>(path: &Path, parse: F) -> Result<T, Error>
where
    T: Clone + Send + Sync + 'static,
    F: FnOnce(&str) -> Result<T, Error>,
{
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let io = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    let checked = SystemTime::now();
    let metadata = fs::metadata(path).map_err(io)?;
    let mtime = metadata.modified().map_err(io)?;
    let len = metadata.len();
    let ino = metadata.ino();
    let ctime = metadata.ctime();

    {
        let mut cache = cache().lock().unwrap_or_else(|e| {
            let mut guard = e.into_inner();
            guard.clear();
            guard
        });
        if let Some(entry) = cache.get_mut(&canonical)
            && entry.mtime == mtime
            && entry.len == len
            && entry.ino == ino
            && entry.ctime == ctime
            && mtime.checked_add(RACY).is_some_and(|t| t <= entry.checked)
        {
            entry.used = tick();
            if let Some(value) = entry.value.downcast_ref::<T>() {
                return Ok(value.clone());
            }
        }
    }

    let text = read_file(path)?;
    let (unchanged, parses) = match cache()
        .lock()
        .unwrap_or_else(|e| {
            let mut guard = e.into_inner();
            guard.clear();
            guard
        })
        .get(&canonical)
    {
        Some(entry) if entry.text == text => {
            (entry.value.downcast_ref::<T>().cloned(), entry.parses)
        }
        entry => (None, entry.map_or(0, |entry| entry.parses)),
    };
    let (value, parses) = match unchanged {
        Some(value) => (value, parses),
        None => (parse(&text)?, parses + 1),
    };
    insert(
        canonical,
        CacheEntry {
            mtime,
            len,
            ino,
            ctime,
            checked,
            text,
            value: Box::new(value.clone()),
            parses,
            used: tick(),
        },
    );
    Ok(value)
}

fn read_yaml<T: DeserializeOwned + Clone + Send + Sync + 'static>(
    dir: &Path,
    file: &Path,
) -> Result<T, Error> {
    cached(&dir.join(file), |text| {
        serde_path_to_error::deserialize(serde_yaml_ng::Deserializer::from_str(text)).map_err(|e| {
            let path = e.path().to_string();
            let location = e.inner().location();
            let path = match (path.as_str(), location) {
                (".", Some(l)) => format!("{}:{}", l.line(), l.column()),
                (".", None) => String::new(),
                _ => path,
            };
            invalid(file, path, from_serde(&e.inner().to_string()))
        })
    })
}

fn read_tokens(dir: &Path, file: &Path) -> Result<TokenGroup, Error> {
    cached(&dir.join(file), |text| {
        let value = serde_json::from_str(text).map_err(|e| {
            invalid(
                file,
                format!("{}:{}", e.line(), e.column()),
                from_serde(&e.to_string()),
            )
        })?;
        group_from_value(value).map_err(|(path, message)| invalid(file, path, message))
    })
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
    let io = |source| Error::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(parent) = path.parent() {
        reject_symlink_dir(parent)?;
        fs::create_dir_all(parent).map_err(io)?;
        reject_symlink_dir(parent)?;
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = parent.join(format!(".rw-tmp-{}-{}", std::process::id(), tick()));
    let write_res = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| std::io::Write::write_all(&mut f, contents.as_bytes()));
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_forgets_the_least_recently_used_file_past_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..MAX_CACHE_FILES + 8 {
            let path = dir.path().join(format!("f{i}.txt"));
            fs::write(&path, i.to_string()).unwrap();
            cached::<String, _>(&path, |text| Ok(text.to_owned())).unwrap();
        }
        assert!(
            cache().lock().unwrap().len() <= MAX_CACHE_FILES,
            "the cache grew past its {MAX_CACHE_FILES}-file cap"
        );
    }
}
