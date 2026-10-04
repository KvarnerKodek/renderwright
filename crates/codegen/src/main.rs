use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use renderwright_codegen::{THEME_FILE, TOKENS_FILE, mantine};

const USAGE: &str = "usage: renderwright-gen mantine [--no-components] <spec-dir> <out-dir>";

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let components = match args.iter().position(|a| a == "--no-components") {
        Some(i) => {
            args.remove(i);
            false
        }
        None => true,
    };
    let [target, spec, out] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if target != "mantine" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let out = Path::new(out);
    let written = mantine(Path::new(spec), components)
        .map_err(|e| e.to_string())
        .and_then(|generated| {
            fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
            for (file, text) in [
                (THEME_FILE, generated.theme),
                (TOKENS_FILE, generated.tokens),
            ] {
                let path = out.join(file);
                fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Ok(())
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("renderwright-gen: {e}");
            ExitCode::FAILURE
        }
    }
}
