//! A repeatable benchmark for the agent loop: edit a spec on disk, render it warm, export its
//! text at every level. Takes the example as a command-line argument, so it stays correct
//! whichever example (or its name) is current.
//!
//! Usage: bench <example-dir> [--breakpoints a,b] [--theme name] [--repeat n] [--format json|text]

use std::path::PathBuf;
use std::time::Instant;

use renderwright_render::{Browser, Cell, Level, Scope, Target};
use renderwright_spec::{self as spec, Spec};
use serde_json::{Value, json};

struct Args {
    example: PathBuf,
    breakpoints: Vec<String>,
    theme: String,
    repeat: usize,
    format: Format,
}

enum Format {
    Json,
    Text,
}

fn parse_args() -> Args {
    let mut example = None;
    let mut breakpoints = vec!["desktop".to_owned(), "mobile".to_owned()];
    let mut theme = "dark".to_owned();
    let mut repeat = 5usize;
    let mut format = Format::Text;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| panic!("{arg} needs a value"));
        match arg.as_str() {
            "--breakpoints" => breakpoints = value().split(',').map(str::to_owned).collect(),
            "--theme" => theme = value(),
            "--repeat" => repeat = value().parse().expect("--repeat is not a number"),
            "--format" => {
                format = match value().as_str() {
                    "json" => Format::Json,
                    "text" => Format::Text,
                    other => panic!("unknown --format `{other}`, want json or text"),
                }
            }
            path if example.is_none() => example = Some(PathBuf::from(path)),
            other => panic!("unexpected argument `{other}`"),
        }
    }
    Args {
        example: example.unwrap_or_else(|| {
            panic!("usage: bench <example-dir> [--breakpoints a,b] [--theme name] [--repeat n] [--format json|text]")
        }),
        breakpoints,
        theme,
        repeat,
        format,
    }
}

/// Milliseconds elapsed since `start`.
fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

fn median(samples: &[f64]) -> f64 {
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }
}

fn stat(name: &str, samples: Vec<f64>) -> (String, Value) {
    (
        name.to_owned(),
        json!({ "median_ms": median(&samples), "samples_ms": samples }),
    )
}

/// A spec identical to `spec` but with its screen's title toggled, to simulate an edit.
fn edited(spec: &Spec, screen: &str, i: usize) -> Spec {
    let mut edited = spec.clone();
    let title = &mut edited.screens.get_mut(screen).expect("screen exists").title;
    *title = format!("{} ({i})", spec.screens[screen].title);
    edited
}

fn chrome() -> String {
    std::env::var("RENDERWRIGHT_CHROME")
        .expect("set RENDERWRIGHT_CHROME to the chrome-headless-shell binary")
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let args = parse_args();
    let base = spec::load(&args.example).unwrap_or_else(|e| panic!("{e}"));
    let screen = base
        .screens
        .keys()
        .next()
        .cloned()
        .unwrap_or_else(|| panic!("{}: no screens", args.example.display()));
    let cell = |breakpoint: &str| Cell {
        target: Target::Screen(screen.clone()),
        breakpoint: breakpoint.to_owned(),
        theme: args.theme.clone(),
    };

    let chrome = chrome();
    let mut steps: Vec<(String, Value)> = Vec::new();

    // Cold browser launch, repeated on its own.
    let mut cold_launch_ms = Vec::with_capacity(args.repeat);
    for _ in 0..args.repeat {
        let started = Instant::now();
        let browser = Browser::launch(&chrome)
            .await
            .unwrap_or_else(|e| panic!("launch chrome: {e}"));
        cold_launch_ms.push(ms(started));
        browser.close().await;
    }
    steps.push(stat("cold_launch_ms", cold_launch_ms));

    // Disk load and validation, each repeat against a fresh edit so the in-process parse
    // cache (crates/spec/src/io.rs) cannot serve it: an agent's load always follows an edit.
    let load_dir = std::env::temp_dir().join(format!("renderwright-bench-load-{}", std::process::id()));
    let (mut load_ms, mut validate_ms) = (Vec::with_capacity(args.repeat), Vec::new());
    for i in 0..args.repeat {
        spec::save(&edited(&base, &screen, i), &load_dir).unwrap_or_else(|e| panic!("{e}"));
        let started = Instant::now();
        let read = spec::read(&load_dir).unwrap_or_else(|e| panic!("{e}"));
        load_ms.push(ms(started));
        let started = Instant::now();
        let diagnostics = spec::validate(&read);
        validate_ms.push(ms(started));
        assert!(
            diagnostics.is_empty(),
            "{}: invalid spec",
            args.example.display()
        );
    }
    let _ = std::fs::remove_dir_all(&load_dir);
    steps.push(stat("load_ms", load_ms));
    steps.push(stat("validate_ms", validate_ms));

    // HTML generation and diff, standalone.
    let after = edited(&base, &screen, 0);
    let mut diff_ms = Vec::with_capacity(args.repeat);
    for _ in 0..args.repeat {
        let started = Instant::now();
        let _ = spec::diff(&base, &after);
        diff_ms.push(ms(started));
    }
    steps.push(stat("diff_ms", diff_ms));

    for breakpoint in &args.breakpoints {
        let cell = cell(breakpoint);
        let mut html_ms = Vec::with_capacity(args.repeat);
        for _ in 0..args.repeat {
            let started = Instant::now();
            renderwright_render::html(&base, &cell).unwrap_or_else(|e| panic!("{e}"));
            html_ms.push(ms(started));
        }
        steps.push(stat(&format!("{breakpoint}.html_ms"), html_ms));
    }

    // The headline loop: an edit already on disk, loaded warm, rendered and exported at every
    // level, for every breakpoint at once.
    let dir = std::env::temp_dir().join(format!("renderwright-bench-{}", std::process::id()));
    spec::save(&base, &dir).unwrap_or_else(|e| panic!("{e}"));
    let browser = Browser::launch(&chrome)
        .await
        .unwrap_or_else(|e| panic!("launch chrome: {e}"));

    let mut open_ms: Vec<Vec<f64>> = args.breakpoints.iter().map(|_| Vec::new()).collect();
    let mut screenshot_ms: Vec<Vec<f64>> = args.breakpoints.iter().map(|_| Vec::new()).collect();
    let mut export_page_ms: Vec<Vec<f64>> = args.breakpoints.iter().map(|_| Vec::new()).collect();
    let mut export_ms: Vec<[Vec<f64>; 3]> = args
        .breakpoints
        .iter()
        .map(|_| [Vec::new(), Vec::new(), Vec::new()])
        .collect();
    let mut loop_ms = Vec::with_capacity(args.repeat);
    let browser_ref = &browser;

    for i in 0..args.repeat {
        spec::save(&edited(&base, &screen, i), &dir).unwrap_or_else(|e| panic!("{e}"));

        let loop_started = Instant::now();
        let loaded = spec::load(&dir).unwrap_or_else(|e| panic!("{e}"));
        let renders = args.breakpoints.iter().map(|breakpoint| {
            let (loaded, cell) = (&loaded, cell(breakpoint));
            async move {
                let snapshot = browser_ref
                    .snapshot(loaded, &cell, None)
                    .await
                    .unwrap_or_else(|e| panic!("{e}"));
                let export_page_ms = ms(export_started);
                let levels = [Level::L0, Level::L1, Level::L2].map(|level| {
                    let started = Instant::now();
                    snapshot
                        .tree
                        .outline(level, &Scope::default())
                        .expect("outline");
                    ms(started)
                });
                (snapshot.times, levels)
            }
        });
        let results = futures::future::join_all(renders).await;
        loop_ms.push(ms(loop_started));

        for (j, (times, export_page_sample, levels)) in results.into_iter().enumerate() {
            open_ms[j].push(times.open_ms);
            screenshot_ms[j].push(times.screenshot_ms);
            export_page_ms[j].push(times.export_ms);
            for (level, sample) in export_ms[j].iter_mut().zip(levels) {
                level.push(sample);
            }
        }
    }
    browser.close().await;
    let _ = std::fs::remove_dir_all(&dir);

    for (j, breakpoint) in args.breakpoints.iter().enumerate() {
        steps.push(stat(&format!("{breakpoint}.open_ms"), open_ms[j].clone()));
        steps.push(stat(
            &format!("{breakpoint}.screenshot_ms"),
            screenshot_ms[j].clone(),
        ));
        steps.push(stat(
            &format!("{breakpoint}.export_ms"),
            export_page_ms[j].clone(),
        ));
        for (level, name) in [0, 1, 2].iter().zip(["l0", "l1", "l2"]) {
            steps.push(stat(
                &format!("{breakpoint}.export_{name}_ms"),
                export_ms[j][*level].clone(),
            ));
        }
    }
    let loop_stat = stat("loop_ms", loop_ms);

    let report = json!({
        "example": args.example.display().to_string(),
        "screen": screen,
        "breakpoints": args.breakpoints,
        "theme": args.theme,
        "repeat": args.repeat,
        "steps": steps.into_iter().collect::<serde_json::Map<_, _>>(),
        "loop_ms": loop_stat.1,
    });

    match args.format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&report).unwrap()),
        Format::Text => {
            println!(
                "{} / {} / theme {} ({} repeats)",
                args.example.display(),
                screen,
                args.theme,
                args.repeat
            );
            for (name, value) in report["steps"].as_object().unwrap() {
                println!("  {name}: {} ms median", value["median_ms"]);
            }
            println!("  loop_ms: {} ms median", report["loop_ms"]["median_ms"]);
        }
    }
}
