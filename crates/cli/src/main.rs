use std::process::ExitCode;

use renderwright_cli::{Args, Command, parse, run};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Result<Args, _> = parse(std::env::args().skip(1));
    let outcome = match args {
        Ok(args) => run(&args).await.and_then(|output| {
            if matches!(args.command, Command::Check | Command::Fmt | Command::Diff) {
                print!("{}", output.report);
            } else {
                let out = args.out.as_ref().ok_or("-o FILE is required")?;
                std::fs::write(out, &output.bytes).map_err(|e| format!("{}: {e}", out.display()))?;
                println!("wrote {} bytes to {}", output.bytes.len(), out.display());
            }
            Ok(output.failed)
        }),
        Err(e) => Err(e),
    };
    match outcome {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
