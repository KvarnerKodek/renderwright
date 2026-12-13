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
            if let Ok(meta) = fs::symlink_metadata(out)
                && meta.is_symlink()
            {
                return Err(format!(
                    "{}: refusing to write into a symlinked directory",
                    out.display()
                ));
            }
            fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
            for (idx, (file, text)) in [
                (THEME_FILE, generated.theme),
                (TOKENS_FILE, generated.tokens),
            ]
            .into_iter()
            .enumerate()
            {
                let path = out.join(file);
                if let Ok(meta) = fs::symlink_metadata(&path)
                    && meta.is_symlink()
                {
                    return Err(format!("{}: refusing to overwrite symlink", path.display()));
                }
                let tmp = out.join(format!(".rw-gen-tmp-{}-{idx}", std::process::id()));
                let write_res = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&tmp)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
                if let Err(e) = write_res {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!("{}: {e}", path.display()));
                }
                if let Err(e) = fs::rename(&tmp, &path) {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!("{}: {e}", path.display()));
                }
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
