use kfind_cli::{
    CliError, ExitStatus, Language, OutputError, TerminalPager, parse_args_from,
    run_agent_hook_with_io, run_init_with_io, run_uninstall_with_io, run_with_io,
    run_with_terminal_pager, write_cli_error,
};
use std::env;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    if env::args_os().nth(1).is_some_and(|arg| {
        arg == "--relation" || arg.to_str().is_some_and(|s| s.starts_with("--relation="))
    }) {
        return kfind_cli::run_relations().unwrap_or_else(|error| {
            eprintln!("kfind: {error}");
            ExitCode::from(2)
        });
    }
    if env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--documents")
    {
        let name = format!("kfind-documents{}", env::consts::EXE_SUFFIX);
        let binary = env::current_exe()
            .ok()
            .map(|p| p.with_file_name(&name))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| name.into());
        return match std::process::Command::new(binary)
            .arg("--caller-version")
            .arg(env!("CARGO_PKG_VERSION"))
            .args(env::args_os().skip(2))
            .status()
        {
            Ok(status) => ExitCode::from(
                status
                    .code()
                    .and_then(|c| u8::try_from(c).ok())
                    .unwrap_or(2),
            ),
            Err(error) => {
                eprintln!(
                    "GitHub Release에서 같은 버전의 kfind-documents를 받아 PATH에 설치하세요 ({error})"
                );
                ExitCode::from(2)
            }
        };
    }
    let language = Language::from_env();
    let args = match parse_args_from(env::args_os(), language) {
        Ok(args) => args,
        Err(error) => {
            if error.use_stderr() {
                let _ = write!(io::stderr(), "{error}");
            } else {
                let _ = write!(io::stdout(), "{error}");
            }
            return ExitCode::from(error.exit_code());
        }
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let stdin_is_terminal = stdin.is_terminal();
    let stdout_is_terminal = stdout.is_terminal();
    let stderr_is_terminal = stderr.is_terminal();
    let mut stderr = BufWriter::new(stderr);

    let result = if args.agent_hook {
        let mut stdout = BufWriter::new(stdout);
        run_agent_hook_with_io(&mut stdin.lock(), &mut stdout)
            .map(|()| ExitStatus::Match)
            .map_err(CliError::AgentHook)
    } else if args.init {
        let mut stdout = BufWriter::new(stdout);
        run_init_with_io(
            &args,
            language,
            stdin.lock(),
            &mut stdout,
            &mut stderr,
            stdin_is_terminal && stderr_is_terminal,
        )
        .map(|()| ExitStatus::Match)
        .map_err(CliError::Init)
    } else if args.uninstall {
        let mut stdout = BufWriter::new(stdout);
        run_uninstall_with_io(
            &args,
            language,
            stdin.lock(),
            &mut stdout,
            &mut stderr,
            stdin_is_terminal && stderr_is_terminal,
        )
        .map(|()| ExitStatus::Match)
        .map_err(CliError::Init)
    } else if let Some(mut pager) =
        TerminalPager::from_args(&args, stdin_is_terminal && stdout_is_terminal)
    {
        let result = run_with_terminal_pager(
            &args,
            language,
            io::empty(),
            pager.writer(),
            &mut stderr,
            stdin_is_terminal,
            stdout_is_terminal,
        );
        let finish_result = pager
            .finish()
            .map_err(OutputError::Io)
            .map_err(CliError::Output);
        result.and_then(|status| finish_result.map(|()| status))
    } else {
        let mut stdout = BufWriter::new(stdout);
        run_with_io(
            &args,
            language,
            stdin.lock(),
            &mut stdout,
            &mut stderr,
            stdin_is_terminal,
            stdout_is_terminal,
        )
    };

    #[cfg(feature = "structured-profile")]
    kfind_matcher::structured_profile::report();

    match result {
        Ok(status) => ExitCode::from(status.code()),
        Err(error) => {
            let _ = write_cli_error(&mut stderr, &error, language);
            ExitCode::from(ExitStatus::Error.code())
        }
    }
}
