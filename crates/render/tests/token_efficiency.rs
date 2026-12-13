use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use renderwright_render::{Browser, Cell, Level, Scope, Target, Tree, TreeNode};
use renderwright_spec::{Spec, load, read, save};
use tiktoken_rs::o200k_base_singleton;

const TOKENIZER: &str = "o200k_base";
const PIXELS_PER_IMAGE_TOKEN: u64 = 750;
const BREAKPOINTS: [&str; 2] = ["desktop", "mobile"];
/// The least a question may save against the PNG of its cell.
const MIN_RATIO: f64 = 10.0;

fn manifest(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

async fn browser() -> Browser {
    let chrome = std::process::Command::new(manifest("../../tools/chromium.sh"))
        .output()
        .unwrap();
    assert!(chrome.status.success(), "tools/chromium.sh failed");
    let chrome = String::from_utf8(chrome.stdout).unwrap();
    Browser::launch(chrome.trim()).await.unwrap()
}

fn cell(screen: &str, breakpoint: &str) -> Cell {
    Cell {
        target: Target::Screen(screen.to_owned()),
        breakpoint: breakpoint.to_owned(),
        theme: "dark".to_owned(),
    }
}

fn tokens(text: &str) -> usize {
    o200k_base_singleton().encode_ordinary(text).len()
}

fn png_size(png: &[u8]) -> (u32, u32) {
    let info = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap()
        .info()
        .clone();
    (info.width, info.height)
}

/// The rendered boxes and text as a bare SVG: one `<rect>` per node, one `<text>` per text.
fn svg(tree: &Tree, (width, height): (u32, u32)) -> String {
    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    fn walk(out: &mut String, nodes: &[TreeNode]) {
        for node in nodes {
            let b = node.bounds;
            writeln!(
                out,
                r#"<rect x="{}" y="{}" width="{}" height="{}"/>"#,
                b.x, b.y, b.width, b.height
            )
            .unwrap();
            if let Some(text) = &node.text {
                writeln!(
                    out,
                    r#"<text x="{}" y="{}">{}</text>"#,
                    b.x,
                    b.y,
                    escape(text)
                )
                .unwrap();
            }
            walk(out, &node.children);
        }
    }
    let mut out =
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">"#);
    out.push('\n');
    walk(&mut out, &tree.nodes);
    out.push_str("</svg>\n");
    out
}

/// Every node's text, depth first.
fn copy(nodes: &[TreeNode]) -> Vec<&str> {
    nodes
        .iter()
        .flat_map(|n| n.text.as_deref().into_iter().chain(copy(&n.children)))
        .collect()
}

/// One node line of an exported outline, parsed back from its text.
#[derive(Debug)]
struct Line {
    depth: usize,
    component: String,
    label: String,
    attrs: Vec<String>,
    text: Option<String>,
}

fn attr<'a>(attrs: &'a [String], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find_map(|a| a.strip_prefix(key)?.strip_prefix('='))
}

impl Line {
    fn attr(&self, key: &str) -> Option<&str> {
        attr(&self.attrs, key)
    }

    /// `component variant=… state=…`, the key of the `styles:` line it shares.
    fn kind(&self) -> String {
        let mut out = self.component.clone();
        for key in ["variant", "state"] {
            if let Some(value) = self.attr(key) {
                write!(out, " {key}={value}").unwrap();
            }
        }
        out
    }

    /// The label, the variant when there is one, and the text.
    fn shown(&self) -> String {
        let mut out = self.label.clone();
        if let Some(variant) = self.attr("variant") {
            write!(out, " variant={variant}").unwrap();
        }
        if let Some(text) = &self.text {
            write!(out, " {text:?}").unwrap();
        }
        out
    }
}

/// An exported outline read back from its text, the only thing a question may use.
struct Outline {
    lines: Vec<Line>,
    styles: Vec<(String, Vec<String>)>,
    issues: Vec<String>,
}

impl Outline {
    fn parse(text: &str) -> Self {
        let mut outline = Self {
            lines: Vec::new(),
            styles: Vec::new(),
            issues: Vec::new(),
        };
        let mut section = "";
        for row in text.lines().skip(1) {
            if row == "styles:" || row == "issues:" {
                section = row;
                continue;
            }
            match section {
                "styles:" => {
                    let (kind, words) = row.split_once(": ").unwrap();
                    let words = words.split(' ').map(str::to_owned).collect();
                    outline.styles.push((kind.to_owned(), words));
                }
                "issues:" => outline.issues.push(row.to_owned()),
                _ => outline.lines.push(Self::line(row)),
            }
        }
        outline
    }

    fn line(row: &str) -> Line {
        let body = row.trim_start();
        let (head, text) = match body.find(" \"") {
            Some(at) => (
                &body[..at],
                Some(serde_json::from_str(&body[at + 1..]).unwrap()),
            ),
            None => (body, None),
        };
        let mut words = head.split(' ').map(str::to_owned);
        let label = words.next().unwrap();
        Line {
            depth: (row.len() - body.len()) / 2,
            component: label.split('#').next().unwrap().to_owned(),
            label,
            attrs: words.collect(),
            text,
        }
    }

    /// A line's value for `key`, from the line itself or the style its kind shares.
    fn attr<'a>(&'a self, line: &'a Line, key: &str) -> Option<&'a str> {
        line.attr(key).or_else(|| {
            let kind = line.kind();
            let (_, words) = self.styles.iter().find(|(k, _)| *k == kind)?;
            attr(words, key)
        })
    }

    /// A line's style words: its own and those its kind shares.
    fn style<'a>(&'a self, line: &'a Line) -> impl Iterator<Item = &'a String> {
        let kind = line.kind();
        let shared = self
            .styles
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(&[][..], |(_, w)| w.as_slice());
        line.attrs.iter().chain(shared)
    }

    fn find(&self, label: &str) -> usize {
        self.lines
            .iter()
            .position(|l| l.label == label)
            .unwrap_or_else(|| panic!("no {label}"))
    }

    /// The label of the first line whose own label contains `word`.
    fn labelled(&self, word: &str) -> String {
        let line = self.lines.iter().find(|l| l.label.contains(word));
        line.unwrap_or_else(|| panic!("no node labelled with {word}"))
            .label
            .clone()
    }

    /// The indices of the line at `at`'s children.
    fn children(&self, at: usize) -> Vec<usize> {
        let depth = self.lines[at].depth;
        (at + 1..self.lines.len())
            .take_while(|&i| self.lines[i].depth > depth)
            .filter(|&i| self.lines[i].depth == depth + 1)
            .collect()
    }

    fn descendants(&self, at: usize) -> impl Iterator<Item = &Line> {
        let depth = self.lines[at].depth;
        self.lines[at + 1..]
            .iter()
            .take_while(move |l| l.depth > depth)
    }
}

/// The id in a `component#id` label.
fn id(label: &str) -> String {
    label
        .split_once('#')
        .expect("a label with an id")
        .1
        .to_owned()
}

/// The export calls one question makes on one rendered cell, and what each cost.
struct Session<'a> {
    tree: &'a Tree,
    calls: Vec<(String, usize)>,
}

impl Session<'_> {
    fn export(&mut self, level: Level, scope: Scope) -> Outline {
        let text = self
            .tree
            .outline(level, &scope)
            .expect("the scope names a node");
        let mut call = format!("{level:?}");
        let named = [
            ("node", &scope.node),
            ("match", &scope.component),
            ("match_variant", &scope.variant),
            ("match_state", &scope.state),
        ];
        for (key, value) in named {
            if let Some(value) = value {
                write!(call, " {key}={value}").unwrap();
            }
        }
        if let Some(depth) = scope.depth {
            write!(call, " depth={depth}").unwrap();
        }
        if scope.issues_only {
            call.push_str(" issues_only");
        }
        self.calls.push((call, tokens(&text)));
        Outline::parse(&text)
    }

    /// The top two levels at L0: how a question learns the ids of the page's parts.
    fn discover(&mut self) -> Outline {
        self.export(
            Level::L0,
            Scope {
                depth: Some(2),
                ..Scope::default()
            },
        )
    }

    fn subtree(&mut self, level: Level, label: &str) -> Outline {
        self.export(
            level,
            Scope {
                node: Some(id(label)),
                ..Scope::default()
            },
        )
    }

    fn cost(&self) -> usize {
        self.calls.iter().map(|(_, t)| t).sum()
    }
}

struct Question {
    ask: &'static str,
    breakpoint: &'static str,
    answer: fn(&mut Session) -> Vec<String>,
    expected: &'static [&'static str],
}

const QUESTIONS: &[Question] = &[
    Question {
        ask: "Which buttons fail contrast?",
        breakpoint: "desktop",
        answer: |s| {
            let issues = Scope {
                issues_only: true,
                ..Scope::default()
            };
            s.export(Level::L0, issues)
                .issues
                .into_iter()
                .filter(|i| i.starts_with("button") && i.contains(": contrast "))
                .collect()
        },
        expected: &[
            "button#header-cta: contrast 3.9:1 < 4.5",
            "button#hero-cta: contrast 3.9:1 < 4.5",
            "button#autonomous-cta: contrast 3.9:1 < 4.5",
            "button#footer-cta: contrast 3.9:1 < 4.5",
        ],
    },
    Question {
        ask: "Which token colours the primary buttons' text?",
        breakpoint: "desktop",
        answer: |s| {
            let header = s.discover().labelled("header");
            let o = s.subtree(Level::L1, &header);
            let mut found: Vec<String> = o
                .lines
                .iter()
                .filter(|l| l.component == "button" && l.attr("variant") == Some("primary"))
                .filter_map(|l| o.attr(l, "color").map(str::to_owned))
                .collect();
            found.dedup();
            found
        },
        expected: &["{color.line}"],
    },
    Question {
        ask: "What state is the email field in, and what does it hold?",
        breakpoint: "mobile",
        answer: |s| {
            let inputs = Scope {
                component: Some("input".to_owned()),
                ..Scope::default()
            };
            let o = s.export(Level::L1, inputs);
            o.lines
                .iter()
                .filter(|l| o.attr(l, "primitive") == Some("input"))
                .map(|l| format!("{} {:?}", l.attr("state").unwrap_or("none"), l.text))
                .collect()
        },
        expected: &["focus Some(\"skipper@example.com\")"],
    },
    Question {
        ask: "What sits under the hero heading?",
        breakpoint: "desktop",
        answer: |s| {
            let hero = s.discover().labelled("hero");
            let o = s.subtree(Level::L0, &hero);
            let title = o
                .lines
                .iter()
                .position(|l| l.component == "title")
                .expect("a title in the hero");
            let parent = (0..title)
                .rev()
                .find(|&i| o.lines[i].depth + 1 == o.lines[title].depth);
            o.children(parent.unwrap())
                .into_iter()
                .skip_while(|&i| i != title)
                .skip(1)
                .flat_map(|i| std::iter::once(&o.lines[i]).chain(o.descendants(i)))
                .map(Line::shown)
                .collect()
        },
        expected: &[
            "lead \"Three cameras and a radar unit, fused on board into a live map of everything around your hull.\"",
            "actions",
            "button#hero-cta \"Get early access\"",
            "button \"See the hardware\"",
        ],
    },
    Question {
        ask: "Which sections does the page have, in order?",
        breakpoint: "mobile",
        answer: |s| {
            let o = s.discover();
            (0..o.lines.len())
                .filter(|&i| o.lines[i].depth == 0)
                .flat_map(|i| match o.lines[i].component.as_str() {
                    "main" => o.children(i),
                    _ => vec![i],
                })
                .map(|i| o.lines[i].label.clone())
                .collect()
        },
        expected: &[
            "header#header",
            "hero_media#home",
            "stats#stats",
            "hardware#product",
            "beyond_cameras#capabilities",
            "pricing#pricing",
            "news#news",
            "footer#footer",
        ],
    },
    Question {
        ask: "Which pricing tier is highlighted, and what is its call to action?",
        breakpoint: "desktop",
        answer: |s| {
            let pricing = s.discover().labelled("pricing");
            let cards = Scope {
                node: Some(id(&pricing)),
                component: Some("card".to_owned()),
                depth: Some(1),
                ..Scope::default()
            };
            let highlighted = s
                .export(Level::L1, cards)
                .lines
                .into_iter()
                .find(|l| l.attr("variant") == Some("highlighted"))
                .expect("a highlighted card in the pricing section");
            let o = s.subtree(Level::L1, &highlighted.label);
            o.descendants(0)
                .filter(|l| {
                    matches!(
                        o.attr(l, "primitive").unwrap_or(&l.component),
                        "heading" | "button"
                    )
                })
                .map(Line::shown)
                .collect()
        },
        expected: &[
            "item_title \"Autonomous\"",
            "button#autonomous-cta variant=primary \"Get early access\"",
        ],
    },
    Question {
        ask: "How does the header nav lay out on mobile?",
        breakpoint: "mobile",
        answer: |s| {
            let nav = s.discover().labelled("nav#");
            let o = s.subtree(Level::L1, &nav);
            let line = &o.lines[o.find(&nav)];
            vec![
                o.style(line)
                    .filter(|a| !a.contains("={") && !a.starts_with('+'))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" "),
            ]
        },
        expected: &["flex=row wrap align=center"],
    },
];

/// examples/seatropy with the primary buttons' ink set to a border colour and a focused email
/// field in the footer.
fn scenario() -> Spec {
    let dir = tempfile::tempdir().unwrap();
    save(
        &read(&manifest("../../examples/seatropy")).unwrap(),
        dir.path(),
    )
    .unwrap();
    let edit = |file: &str, from: &str, to: &str| {
        let path = dir.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
    };
    edit(
        "components/button.yaml",
        "    color: '{color.on-accent}'\n",
        "    color: '{color.line}'\n",
    );
    edit("spec.yaml", "- hero_copy\n", "- hero_copy\n- email\n");
    fs::write(
        dir.path().join("components/email.yaml"),
        "primitive: input\nprops:\n  padding: '{space.3}'\n  radius: '{radius.full}'\n  typography: '{type.body}'\n  background: '{color.panel}'\n  color: '{color.ink}'\n  border: '{border.line}'\nstates:\n  default: {}\n  focus:\n    shadow: '{shadow.focus}'\n",
    )
    .unwrap();
    edit(
        "components/cta.yaml",
        "  - component: button\n    variant: secondary\n    text: Contact us\n",
        "  - id: email\n    component: email\n    state: focus\n    text: skipper@example.com\n    props:\n      type: email\n      label: Email\n  - component: button\n    variant: secondary\n    text: Contact us\n",
    );
    load(dir.path()).unwrap_or_else(|e| panic!("{e}"))
}

fn report(rows: &str, questions: &str) -> String {
    format!(
        "# Token efficiency\n\n\
Generated by `crates/render/tests/token_efficiency.rs`, which fails when this file differs from a \
fresh run, or when a question costs more than 1/{MIN_RATIO} of its cell's PNG; \
`RENDERWRIGHT_BLESS=1` rewrites it.\n\n\
Text is counted with tiktoken-rs `{TOKENIZER}`, an offline proxy: it is not the tokenizer of the \
model that reads the export. PNG is the full-page screenshot at w×h/{PIXELS_PER_IMAGE_TOKEN} tokens, \
before any downscaling a model applies. SVG is the rendered boxes and text as bare `<rect>` and \
`<text>` elements, without fills or fonts, so it is a lower bound for an SVG of the page.\n\n\
## Questions\n\n\
Each question is answered by a function that reads only the outline text of the export calls it \
makes, on seatropy with the primary buttons' ink set to `{{color.line}}` and a focused email field \
added to the footer. Its cost is every call it makes, including the L0 `depth=2` call that tells it \
the ids of the page's parts; it uses no id it has not read. PNG/q and SVG/q compare that cost with \
the PNG and the SVG of the cell.\n\n\
| question | cell | calls | tokens | PNG/q | SVG/q | answer |\n\
|---|---|---|---:|---:|---:|---|\n\
{questions}\n\
## Whole page\n\n\
Each row is one seatropy screen at one breakpoint, dark theme, exported whole: the cost of reading \
the entire page at once. Copy is the page's text alone, one line per node, the floor for any \
representation that carries the words, so no whole-page text export can beat PNG/copy here.\n\n\
| cell | PNG size | PNG | SVG | copy | L0 | L1 | PNG/copy | PNG/L0 | PNG/L1 | SVG/L0 | SVG/L1 |\n\
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n\
{rows}"
    )
}

fn cells(values: &[String]) -> String {
    values
        .iter()
        .map(|v| format!("`{}`", v.replace('|', "\\|")))
        .collect::<Vec<_>>()
        .join("<br>")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_committed_table_matches_a_fresh_run_and_every_question_is_answered() {
    let spec = load(&manifest("../../examples/seatropy")).unwrap_or_else(|e| panic!("{e}"));
    let browser = browser().await;
    let ratio = |a: usize, b: usize| a as f64 / b as f64;
    let mut rows = String::new();
    for screen in spec.screens.keys() {
        for breakpoint in BREAKPOINTS {
            let cell = cell(screen, breakpoint);
            let tree = browser.export(&spec, &cell, None).await.unwrap().tree;
            let size = png_size(&browser.render(&spec, &cell).await.unwrap().png);
            let png =
                (u64::from(size.0) * u64::from(size.1)).div_ceil(PIXELS_PER_IMAGE_TOKEN) as usize;
            let svg = tokens(&svg(&tree, size));
            let copy = tokens(&copy(&tree.nodes).join("\n"));
            let (l0, l1) = (tokens(&tree.text(Level::L0)), tokens(&tree.text(Level::L1)));
            writeln!(
                rows,
                "| {cell} | {}×{} | {png} | {svg} | {copy} | {l0} | {l1} | {:.1}x | {:.1}x | {:.1}x | {:.1}x | {:.1}x |",
                size.0,
                size.1,
                ratio(png, copy),
                ratio(png, l0),
                ratio(png, l1),
                ratio(svg, l0),
                ratio(svg, l1),
            )
            .unwrap();
        }
    }

    let scenario = scenario();
    let mut questions = String::new();
    let mut wrong = Vec::new();
    let mut costly = Vec::new();
    for q in QUESTIONS {
        let cell = cell("home", q.breakpoint);
        let tree = browser.export(&scenario, &cell, None).await.unwrap().tree;
        let size = png_size(&browser.render(&scenario, &cell).await.unwrap().png);
        let png = (u64::from(size.0) * u64::from(size.1)).div_ceil(PIXELS_PER_IMAGE_TOKEN) as usize;
        let svg = tokens(&svg(&tree, size));
        let mut session = Session {
            tree: &tree,
            calls: Vec::new(),
        };
        let answer = (q.answer)(&mut session);
        let cost = session.cost();
        if answer != q.expected {
            wrong.push(format!(
                "{}\n  got {answer:?}\n  expected {:?}",
                q.ask, q.expected
            ));
        }
        if ratio(png, cost) < MIN_RATIO {
            costly.push(format!(
                "{}: {cost} tokens against a {png}-token PNG is {:.1}x, under {MIN_RATIO}x",
                q.ask,
                ratio(png, cost)
            ));
        }
        let calls: Vec<String> = session
            .calls
            .iter()
            .map(|(call, t)| format!("{call} ({t})"))
            .collect();
        writeln!(
            questions,
            "| {} | {cell} | {} | {cost} | {:.1}x | {:.1}x | {} |",
            q.ask,
            calls.join("<br>"),
            ratio(png, cost),
            ratio(svg, cost),
            cells(&answer)
        )
        .unwrap();
    }
    browser.close().await;

    let fresh = report(&rows, &questions);
    // Chromium rasterization changes PNG token counts between macOS and Linux.
    let path = manifest(if cfg!(target_os = "macos") {
        "../../TOKENS.macos.md"
    } else {
        "../../TOKENS.md"
    });
    if std::env::var_os("RENDERWRIGHT_BLESS").is_some() {
        fs::write(&path, &fresh).unwrap();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(costly.is_empty(), "{}", costly.join("\n"));
    let committed = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        fresh, committed,
        "TOKENS.md is stale; rerun with RENDERWRIGHT_BLESS=1"
    );
}
