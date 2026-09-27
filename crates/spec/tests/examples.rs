use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use renderwright_spec::{
    CONTENT_PROPS, COUNT_PROPS, DESIGN_PROPS, LAYOUT_PROPS, Scalar, Spec, TokenType, inputs, load,
    read, read_manifest, save, stamp, token_ref, validate,
};

const POSTER_PREFIX: &str = "data:image/webp;base64,";
const POSTER_MAX_CHARS: usize = 150_000;

fn spacex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/spacex")
}

fn spec() -> Spec {
    load(&spacex()).unwrap_or_else(|e| panic!("{e}"))
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn luminance(hex: &str) -> f64 {
    let hex = hex.strip_prefix('#').unwrap();
    assert_eq!(hex.len(), 6, "opaque #rrggbb expected, found #{hex}");
    [0, 2, 4]
        .iter()
        .map(|&i| {
            let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(c, w)| c * w)
        .sum()
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn color(spec: &Spec, path: &str) -> String {
    spec.themes["dark"]
        .resolved()
        .into_iter()
        .find(|t| t.path == path)
        .unwrap_or_else(|| panic!("no token {path}"))
        .value
        .as_str()
        .unwrap()
        .to_owned()
}

/// The pixel size a WebP header declares.
fn webp_size(b: &[u8]) -> (u32, u32) {
    assert!(
        b.len() > 30 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP",
        "not a WebP"
    );
    let le24 = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], 0]);
    let le16 = |at: usize| u32::from(u16::from_le_bytes([b[at], b[at + 1]]));
    match &b[12..16] {
        b"VP8X" => (le24(24) + 1, le24(27) + 1),
        b"VP8 " => (le16(26) & 0x3fff, le16(28) & 0x3fff),
        b"VP8L" => {
            let bits = u32::from_le_bytes(b[21..25].try_into().unwrap());
            ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
        }
        other => panic!("unknown WebP chunk {other:?}"),
    }
}

#[test]
fn spacex_is_valid() {
    assert_eq!(validate(&read(&spacex()).unwrap()), vec![]);
}

#[test]
fn spacex_round_trips_byte_for_byte() {
    let spec = spec();
    let out = tempfile::tempdir().unwrap();
    save(&spec, out.path()).unwrap();
    let (before, after) = (files(&spacex()), files(out.path()));
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &before {
        assert!(
            bytes == &after[path],
            "{} changed on save",
            spacex().join(path).display()
        );
    }
    assert_eq!(load(out.path()).unwrap(), spec);
}

#[test]
fn brand_colours_match_the_spec() {
    let spec = spec();
    assert_eq!(spec.themes.keys().collect::<Vec<_>>(), ["dark"]);
    assert_eq!(color(&spec, "color.bg"), "#050507");
    assert_eq!(color(&spec, "color.ink"), "#f5f6f8");
    assert_eq!(color(&spec, "color.accent"), "#ff5a2d");
}

#[test]
fn borders_reach_three_to_one_against_the_background() {
    let spec = spec();
    let bg = color(&spec, "color.bg");
    let borders: Vec<_> = spec.themes["dark"]
        .resolved()
        .into_iter()
        .filter(|t| t.kind == TokenType::Border)
        .collect();
    assert!(!borders.is_empty());
    for border in borders {
        let c = border.value["color"].as_str().unwrap();
        if c.len() == 9 && c.ends_with("00") {
            continue;
        }
        let ratio = contrast(c, &bg);
        assert!(ratio >= 3.0, "{}: {c} is {ratio:.2}:1", border.path);
    }
}

#[test]
fn components_use_tokens_for_every_design_value() {
    let spec = spec();
    for (name, component) in &spec.components {
        let layers = std::iter::once(("props".to_owned(), &component.props))
            .chain(
                component
                    .variants
                    .iter()
                    .map(|(v, p)| (format!("variants.{v}"), p)),
            )
            .chain(
                component
                    .states
                    .iter()
                    .map(|(s, p)| (format!("states.{s}"), p)),
            );
        for (layer, props) in layers {
            for (key, value) in props {
                let at = format!("{name}.{layer}.{key}");
                let key = key.as_str();
                if DESIGN_PROPS.iter().any(|(k, _)| *k == key) {
                    assert!(
                        matches!(value, Scalar::Str(s) if token_ref(s).is_some()),
                        "{at}: {value:?} is not a token reference"
                    );
                } else {
                    assert!(
                        LAYOUT_PROPS.iter().any(|(k, _)| *k == key)
                            || COUNT_PROPS.iter().any(|(k, ..)| *k == key)
                            || CONTENT_PROPS.contains(&key),
                        "{at}: `{key}` is neither a design, layout nor content prop"
                    );
                }
            }
        }
    }
}

#[test]
fn the_component_set_is_complete() {
    let spec = spec();
    for name in [
        "nav",
        "nav_link",
        "button",
        "eyebrow",
        "stat",
        "card",
        "tier",
        "news_item",
        "hero_media",
    ] {
        assert!(spec.components.contains_key(name), "no component {name}");
    }
    let button = &spec.components["button"];
    assert_eq!(
        button.variants.keys().collect::<Vec<_>>(),
        ["primary", "secondary", "ghost"]
    );
    assert_eq!(
        button.states.keys().collect::<Vec<_>>(),
        ["default", "hover", "focus", "disabled"]
    );
}

#[test]
fn button_states_keep_every_variant_look() {
    let button = &spec().components["button"];
    let variant_props: BTreeSet<_> = button.variants.values().flat_map(|p| p.keys()).collect();
    for (state, props) in &button.states {
        for key in props.keys() {
            assert!(
                !variant_props.contains(key),
                "button.states.{state}.{key} overrides a variant"
            );
        }
    }
}

#[test]
fn tracked_mono_labels_are_uppercase_like_the_site() {
    let spec = spec();
    let resolved = spec.themes["dark"].resolved();
    let family = |path: &str| resolved.iter().find(|t| t.path == path).map(|t| &t.value);
    let mono: BTreeSet<_> = resolved
        .iter()
        .filter(|t| {
            t.kind == TokenType::Typography
                && t.value["fontFamily"] == *family("font.mono").unwrap()
                && t.value.get("letterSpacing").is_some()
        })
        .map(|t| t.path.as_str())
        .collect();
    assert!(mono.contains("type.label"), "no mono typography found");
    for (name, component) in &spec.components {
        let Some(Scalar::Str(typography)) = component.props.get("typography") else {
            continue;
        };
        if name == "brand" || !mono.contains(token_ref(typography).unwrap()) {
            continue;
        }
        assert_eq!(
            component.props.get("case"),
            Some(&Scalar::Str("uppercase".into())),
            "{name} is a tracked mono label without case: uppercase"
        );
    }
}

#[test]
fn the_hero_poster_is_an_embedded_1280x720_webp() {
    let spec = spec();
    let hero = &spec.components["hero_media"];
    assert_eq!(hero.primitive, "media");
    let Some(Scalar::Str(src)) = hero.props.get("src") else {
        panic!("hero_media has no src");
    };
    assert!(src.len() < POSTER_MAX_CHARS, "src is {} chars", src.len());
    let data = src
        .strip_prefix(POSTER_PREFIX)
        .unwrap_or_else(|| panic!("src does not start with {POSTER_PREFIX}"));
    let bytes = STANDARD.decode(data).unwrap();
    assert_eq!(webp_size(&bytes), (1280, 720));
    assert!(
        validate(&spec)
            .iter()
            .all(|d| !d.to_string().contains("src")),
        "a diagnostic mentions src"
    );
}

#[test]
fn every_home_section_is_a_named_component_the_screen_composes() {
    let spec = spec();
    let home = &spec.screens["home"];
    let mut sections = Vec::new();
    for node in &home.body {
        match node.component.as_str() {
            "main" => sections.extend(&node.children),
            _ => sections.push(node),
        }
    }
    let names: Vec<&str> = sections.iter().map(|n| n.component.as_str()).collect();
    assert_eq!(
        names,
        [
            "header",
            "hero_media",
            "stats",
            "hardware",
            "beyond_cameras",
            "pricing",
            "news",
            "footer"
        ]
    );
    for node in sections {
        assert!(
            node.children.is_empty(),
            "{} lists children in the screen",
            node.component
        );
        assert!(
            !spec.children(node).is_empty(),
            "{} holds nothing",
            node.component
        );
    }
    let nested = |outer: &str, inner: &str| {
        spec.components[outer]
            .children
            .iter()
            .any(|n| n.component == inner)
    };
    assert!(nested("pricing", "tiers") && nested("footer", "cta"));
}

fn mantine_contract() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantine-contract")
}

#[test]
fn mantine_contract_is_valid() {
    let spec = load(&mantine_contract()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(spec.themes.keys().collect::<Vec<_>>(), ["light", "dark"]);
    assert!(spec.components.values().all(|c| c.mantine.is_some()));
}

#[test]
fn mantine_contract_round_trips_byte_for_byte() {
    let dir = mantine_contract();
    let out = tempfile::tempdir().unwrap();
    save(&load(&dir).unwrap(), out.path()).unwrap();
    for file in inputs(&read_manifest(&dir).unwrap()) {
        assert!(
            fs::read(dir.join(&file)).unwrap() == fs::read(out.path().join(&file)).unwrap(),
            "{} changed on save",
            file.display()
        );
    }
}

#[test]
fn mantine_contract_goldens_carry_its_stamp() {
    let dir = mantine_contract();
    let stamp = stamp(&dir).unwrap();
    for (file, header) in [
        ("theme.generated.ts", format!("// sha256:{stamp}\n")),
        ("tokens.generated.css", format!("/* sha256:{stamp} */\n")),
    ] {
        let text = fs::read_to_string(dir.join("expected").join(file)).unwrap();
        assert!(
            text.starts_with(&header),
            "{file} does not start with {header}"
        );
    }
}
