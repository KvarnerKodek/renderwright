use std::process::ExitCode;

use renderwright_cli::{Args, Command, parse, run};

#[tokio::main]
async fn main() -> ExitCode {
    // These local workflows consume catalog JSON through the same executable.
    let mut argv = std::env::args_os().skip(1);
    if let Some(cmd) = argv.next()
        && matches!(
            cmd.to_str(),
            Some("export" | "audit" | "review" | "explore" | "compare")
        )
    {
        let result = std::env::current_exe().and_then(|exe| {
            std::process::Command::new("node")
                .args(["-e", include_str!("workflow.cjs"), "--"])
                .arg(exe)
                .arg(cmd)
                .args(argv)
                .status()
        });
        return match result {
            Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
            Err(err) => {
                eprintln!("Node workflow failed: {err}");
                ExitCode::FAILURE
            }
        };
    }
    let args: Result<Args, _> = parse(std::env::args().skip(1));
    let outcome = match args {
        Ok(args) => run(&args).await.and_then(|output| {
            if matches!(args.command, Command::Check | Command::Fmt | Command::Diff) {
                print!("{}", output.report);
            } else {
                let out = args.out.as_ref().ok_or("-o FILE is required")?;
                std::fs::write(out, &output.bytes)
                    .map_err(|e| format!("{}: {e}", out.display()))?;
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
