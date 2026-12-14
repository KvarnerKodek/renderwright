use std::path::{Path, PathBuf};

use renderwright_render::{Browser, Cell, Level, Target};
use renderwright_spec::{Spec, bundle, diff, lint, load, read_base, save};

pub const USAGE: &str = "usage: renderwright <html|fragment|pdf|png|check> <spec-dir> <screen> \
[--theme NAME] [--breakpoint NAME] [--locale NAME] [--outline L0|L1|L2] [-o FILE]\n       renderwright fmt|diff <spec-dir>\n       renderwright bundle|catalog|studio <spec-dir> -o FILE\n       renderwright explore|compare|audit|review|export <spec-dir> -o DIR [--help]\n       renderwright css <spec-dir> [--theme NAME] [--components] [-o FILE]";

const CHROMES: &[&str] = &[
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Html,
    Fragment,
    Pdf,
    Png,
    Check,
    Fmt,
    Diff,
    Bundle,
    Css,
    Studio,
    Catalog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub dir: PathBuf,
    pub screen: String,
    pub theme: Option<String>,
    pub breakpoint: Option<String>,
    pub locale: Option<String>,
    pub outline: Option<Level>,
    pub components: bool,
    pub out: Option<PathBuf>,
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
    let mut args = args.into_iter();
    let command = match args.next().as_deref() {
        Some("html") => Command::Html,
        Some("fragment") => Command::Fragment,
        Some("pdf") => Command::Pdf,
        Some("png") => Command::Png,
        Some("check") => Command::Check,
        Some("fmt") => Command::Fmt,
        Some("diff") => Command::Diff,
        Some("studio") => Command::Studio,
        Some("catalog") => Command::Catalog,
        Some("css") => Command::Css,
        Some("bundle") => Command::Bundle,
        other => return Err(format!("unknown command {other:?}\n{USAGE}")),
    };
    let mut positional = Vec::new();
    let mut parsed = Args {
        command,
        dir: PathBuf::new(),
        screen: String::new(),
        theme: None,
        breakpoint: None,
        locale: None,
        outline: None,
        components: false,
        out: None,
    };
    while let Some(arg) = args.next() {
        let mut value = |flag: &str| args.next().ok_or(format!("{flag} needs a value\n{USAGE}"));
        match arg.as_str() {
            "--theme" => parsed.theme = Some(value("--theme")?),
            "--breakpoint" => parsed.breakpoint = Some(value("--breakpoint")?),
            "--locale" => parsed.locale = Some(value("--locale")?),
            "--components" => parsed.components = true,
            "--outline" => {
                parsed.outline = Some(match value("--outline")?.as_str() {
                    "L0" => Level::L0,
                    "L1" => Level::L1,
                    "L2" => Level::L2,
                    other => return Err(format!("unknown level `{other}`")),
                })
            }
            "-o" => parsed.out = Some(PathBuf::from(value("-o")?)),
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag}\n{USAGE}")),
            _ => positional.push(arg),
        }
    }
    if matches!(
        command,
        Command::Fmt
            | Command::Diff
            | Command::Bundle
            | Command::Css
            | Command::Studio
            | Command::Catalog
    ) {
        let [dir] = <[String; 1]>::try_from(positional)
            .map_err(|_| format!("expected <spec-dir>\n{USAGE}"))?;
        parsed.dir = PathBuf::from(dir);
        return Ok(parsed);
    }
    let [dir, screen] = <[String; 2]>::try_from(positional)
        .map_err(|_| format!("expected <spec-dir> <screen>\n{USAGE}"))?;
    parsed.dir = PathBuf::from(dir);
    parsed.screen = screen;
    Ok(parsed)
}

/// The cell to render: the named theme and breakpoint, else the first theme and, for a PDF, the
/// first paper breakpoint, else the first breakpoint.
pub fn cell(spec: &Spec, args: &Args) -> Result<Cell, String> {
    let pick = |kind: &str, wanted: &Option<String>, names: Vec<&String>| match wanted {
        Some(name) if names.contains(&name) => Ok(name.clone()),
        Some(name) => Err(format!("no {kind} `{name}` in the spec")),
        None => names
            .first()
            .map(|n| (*n).clone())
            .ok_or(format!("the spec has no {kind}")),
    };
    let paper = args.command == Command::Pdf;
    let mut breakpoints: Vec<_> = spec.breakpoints.keys().collect();
    if paper {
        breakpoints.sort_by_key(|n| !spec.breakpoints[*n].paper);
    }
    if !spec.screens.contains_key(&args.screen) {
        return Err(format!("no screen `{}` in the spec", args.screen));
    }
    Ok(Cell {
        target: Target::Screen(args.screen.clone()),
        breakpoint: pick("breakpoint", &args.breakpoint, breakpoints)?,
        theme: pick("theme", &args.theme, spec.themes.keys().collect())?,
    })
}

pub fn chrome() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("RENDERWRIGHT_CHROME") {
        return Ok(PathBuf::from(path));
    }
    CHROMES
        .iter()
        .map(Path::new)
        .find(|p| p.exists())
        .map(Path::to_path_buf)
        .ok_or("set RENDERWRIGHT_CHROME to a chrome-headless-shell or Chrome binary".to_owned())
}

/// What a command writes or prints: the bytes for a file and the report for the terminal.
pub struct Output {
    pub bytes: Vec<u8>,
    pub report: String,
    pub failed: bool,
}

pub async fn run(args: &Args) -> Result<Output, String> {
    let mut spec = load(&args.dir).map_err(|e| e.to_string())?;
    if let Some(locale) = &args.locale {
        if !spec.strings.contains_key(locale) {
            let known: Vec<_> = spec.strings.keys().cloned().collect();
            return Err(format!(
                "no locale `{locale}` in the spec, it has {}",
                known.join(", ")
            ));
        }
        spec.locale = Some(locale.clone());
    }
    if args.command == Command::Fmt {
        save(&spec, &args.dir).map_err(|e| e.to_string())?;
        return Ok(Output {
            bytes: Vec::new(),
            report: format!("formatted {}\n", args.dir.display()),
            failed: false,
        });
    }
    if args.command == Command::Diff {
        let base = read_base(&args.dir).map_err(|e| e.to_string())?;
        let report = match base {
            Some(base) => diff(&base, &spec).join("\n") + "\n",
            None => "the spec extends no base\n".to_owned(),
        };
        return Ok(Output {
            bytes: Vec::new(),
            report,
            failed: false,
        });
    }
    if args.command == Command::Css {
        let theme_name = match &args.theme {
            Some(name) if spec.themes.contains_key(name) => name.clone(),
            Some(name) => return Err(format!("no theme `{name}` in the spec")),
            None => spec
                .themes
                .keys()
                .next()
                .cloned()
                .ok_or("the spec has no theme")?,
        };
        let css = if args.components {
            renderwright_render::stylesheet(&spec, &theme_name).map_err(|e| e.to_string())?
        } else {
            format!("{}\n", renderwright_render::theme_rule(&spec.themes[&theme_name]))
        };
        return Ok(Output {
            bytes: css.into_bytes(),
            report: String::new(),
            failed: false,
        });
    }
    if matches!(args.command, Command::Studio | Command::Catalog) {
        use renderwright_render::studio;
        let bytes = if args.command == Command::Studio {
            studio::studio(&spec).into_bytes()
        } else {
            studio::catalog(&spec).to_string().into_bytes()
        };
        return Ok(Output {
            bytes,
            report: String::new(),
            failed: false,
        });
    }
    if args.command == Command::Bundle {
        let mut bytes = serde_json::to_vec(&bundle(&spec)).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        return Ok(Output {
            bytes,
            report: String::new(),
            failed: false,
        });
    }
    let cell = cell(&spec, args)?;
    if args.command == Command::Html {
        let html = renderwright_render::html(&spec, &cell).map_err(|e| e.to_string())?;
        let bytes = renderwright_render::document(&html).into_bytes();
        return Ok(Output {
            bytes,
            report: String::new(),
            failed: false,
        });
    }
    if args.command == Command::Fragment {
        let fragment = renderwright_render::fragment(&spec, &cell).map_err(|e| e.to_string())?;
        return Ok(Output {
            bytes: fragment.into_bytes(),
            report: String::new(),
            failed: false,
        });
    }
    let browser = Browser::launch(chrome()?)
        .await
        .map_err(|e| e.to_string())?;
    let result = render(&browser, &spec, &cell, args).await;
    browser.close().await;
    result
}

async fn render(
    browser: &Browser,
    spec: &Spec,
    cell: &Cell,
    args: &Args,
) -> Result<Output, String> {
    let fail = |e: renderwright_render::BrowserError| e.to_string();
    let mut output = Output {
        bytes: Vec::new(),
        report: String::new(),
        failed: false,
    };
    match args.command {
        Command::Png => output.bytes = browser.render(spec, cell).await.map_err(fail)?.png,
        Command::Pdf => output.bytes = browser.pdf(spec, cell).await.map_err(fail)?,
        Command::Check => {
            let export = browser.export(spec, cell, None).await.map_err(fail)?;
            if let Some(level) = args.outline {
                output.report = export.tree.text(level);
            }
            let base = read_base(&args.dir).map_err(|e| e.to_string())?;
            let lints = lint(spec, base.as_ref());
            output.failed = !lints.is_empty();
            for line in lints {
                output.report.push_str(&format!("lint {line}\n"));
            }
            let issues = export.tree.issues();
            output.failed |= !issues.is_empty();
            for (node, issue) in issues {
                output
                    .report
                    .push_str(&format!("{}: {issue}\n", node.label()));
            }
            if !output.failed {
                output.report.push_str("no issues\n");
            }
        }
        Command::Html
        | Command::Fragment
        | Command::Fmt
        | Command::Diff
        | Command::Bundle
        | Command::Css
        | Command::Studio
        | Command::Catalog => {
            unreachable!("no browser needed")
        }
    }
    Ok(output)
}
