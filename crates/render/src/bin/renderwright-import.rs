//! Drafts a spec directory from a live page: captures the page's DOM and computed styles in a
//! browser at one breakpoint, then writes the spec, its `light` tokens and its components.
//!
//! Usage: renderwright-import <url|file> --out <dir> [--screen home] [--breakpoint desktop]
//!        [--width w --height h] [--name name] [--chrome path]
//!
//! The chrome defaults to `RENDERWRIGHT_CHROME`; desktop, tablet and mobile have default sizes.

use std::error::Error;
use std::path::PathBuf;

use renderwright_render::{capture, cluster, draft};
use renderwright_spec::{Breakpoint, save, validate};

struct Args {
    source: String,
    out: PathBuf,
    screen: String,
    breakpoint: String,
    size: Breakpoint,
    name: String,
    chrome: String,
}

fn parse_args() -> Args {
    let mut source = None;
    let mut out = None;
    let mut screen = "home".to_owned();
    let mut breakpoint = "desktop".to_owned();
    let (mut width, mut height) = (None, None);
    let mut name = None;
    let mut chrome = std::env::var("RENDERWRIGHT_CHROME").ok();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| panic!("{arg} needs a value"));
        let mut number = || value().parse::<u32>().expect("not a whole number");
        match arg.as_str() {
            "--out" => out = Some(PathBuf::from(value())),
            "--screen" => screen = value(),
            "--breakpoint" => breakpoint = value(),
            "--width" => width = Some(number()),
            "--height" => height = Some(number()),
            "--name" => name = Some(value()),
            "--chrome" => chrome = Some(value()),
            source_arg if source.is_none() => source = Some(source_arg.to_owned()),
            other => panic!("unexpected argument `{other}`"),
        }
    }
    let defaults = match breakpoint.as_str() {
        "desktop" => Some((1280, 800)),
        "tablet" => Some((834, 1194)),
        "mobile" => Some((390, 844)),
        _ => None,
    };
    let size = match (width, height, defaults) {
        (Some(width), Some(height), _) => Breakpoint { width, height },
        (width, height, Some((w, h))) => Breakpoint {
            width: width.unwrap_or(w),
            height: height.unwrap_or(h),
        },
        _ => panic!("breakpoint `{breakpoint}` needs --width and --height"),
    };
    let out = out.expect("--out <dir> is required");
    let name = name.unwrap_or_else(|| {
        out.file_name()
            .map_or("imported".to_owned(), |n| n.to_string_lossy().into_owned())
    });
    Args {
        source: source.expect("a url or file to import is required"),
        out,
        screen,
        breakpoint,
        size,
        name,
        chrome: chrome.expect("--chrome or RENDERWRIGHT_CHROME is required"),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = parse_args();
    let url = if args.source.contains("://") {
        args.source.clone()
    } else {
        format!("file://{}", std::fs::canonicalize(&args.source)?.display())
    };
    let captured = capture(&args.chrome, &url, args.size.width, args.size.height).await?;
    let spec = cluster(draft(
        &captured,
        &args.name,
        &args.screen,
        &args.breakpoint,
        args.size,
    ));
    let problems = validate(&spec);
    if !problems.is_empty() {
        let lines: Vec<_> = problems.iter().map(ToString::to_string).collect();
        return Err(format!("the draft is not a valid spec:\n{}", lines.join("\n")).into());
    }
    save(&spec, &args.out)?;
    println!(
        "{}: {} components, {} top-level nodes in screen `{}`",
        args.out.display(),
        spec.components.len(),
        spec.screens[&args.screen].body.len(),
        args.screen
    );
    Ok(())
}
