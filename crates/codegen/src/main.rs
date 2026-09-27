use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use renderwright_codegen::{THEME_FILE, TOKENS_FILE, mantine};

const USAGE: &str = "usage: renderwright-gen mantine <spec-dir> <out-dir>";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [target, spec, out] = args.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if target != "mantine" {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let out = Path::new(out);
    let written = mantine(Path::new(spec))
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
