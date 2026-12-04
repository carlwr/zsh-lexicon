//! Output routing: JSON/help/version → stdout, errors → stderr.
//!
//! Exit-code contract mirrors `dev-docs/cli-policy.md`.

use clap::error::ErrorKind;
use serde_json::Value;
use std::io::{IsTerminal, Write};

/// Compact JSON (single line + `\n`) by default; `--pretty` → indented.
/// `batch` never calls this — it writes its own compact lines per request.
pub fn emit(value: &Value, pretty: bool) -> std::io::Result<()> {
    write_stdout(render(value, pretty).as_bytes())
}

/// Always emit indented JSON.
pub fn emit_pretty(value: &Value) -> std::io::Result<()> {
    emit(value, true)
}

/// Write and flush, surfacing every error — `print!` would panic instead.
pub fn write_stdout(bytes: &[u8]) -> std::io::Result<()> {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(bytes)?;
    stdout.flush()
}

/// Restore `SIGPIPE`'s default action, which the Rust runtime sets to
/// ignore: a write to a reader that has gone away (`zshref list | head`)
/// then kills the process silently, as it kills C tools, and the parent
/// sees the signal. Covers every write, dependencies' included. Call first
/// in `main`.
///
/// Considered handling the `BrokenPipe` errors the ignored signal yields
/// instead; picked the signal: to a parent, an exit code is no signal
/// death, and each write path would need the handling.
#[cfg(unix)]
pub fn restore_sigpipe_default() {
    // SAFETY: sets a disposition, installs no handler; nothing in the
    // process relies on `SIGPIPE` being ignored.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
pub fn restore_sigpipe_default() {}

/// Exit status for a write to a reader that has gone away, where no
/// `SIGPIPE` ended the process (Windows; the signal blocked): what a Unix
/// shell shows for that signal (128 + 13), so `$?` is the same either way.
pub const READER_GONE_EXIT: i32 = 141;

/// A write to a reader that has gone away, surfaced as an error: answered
/// with `READER_GONE_EXIT` and no message.
pub fn is_broken_pipe(err: &anyhow::Error) -> bool {
    err.chain().any(|e| {
        e.downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
    })
}

/// Render JSON exactly as `emit` writes it to stdout.
pub fn render(value: &Value, pretty: bool) -> String {
    let s = if pretty {
        serde_json::to_string_pretty(value)
    } else {
        serde_json::to_string(value)
    }
    .unwrap_or_else(|_| "null".to_string());
    format!("{s}\n")
}

/// Translate a clap error to an exit code, routing output to the right stream.
/// `DisplayHelp`/`DisplayVersion` → stdout (explicit help/version request);
/// implicit bad-input help stays on stderr. Display output uses
/// `StyledStr::ansi()` when color is enabled so styling isn't lost
/// (clap's `Display` strips ANSI). User errors → 2; internal errors → 1.
/// A failed stdout write is returned; stderr writes are best-effort — with
/// stderr gone, the exit code is all that can report.
pub fn handle_clap_error(err: clap::Error) -> std::io::Result<i32> {
    match err.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            write_to_stdout(&err)?;
            Ok(0)
        }
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            write_to_stderr(&err);
            Ok(2)
        }
        ErrorKind::InvalidValue
        | ErrorKind::UnknownArgument
        | ErrorKind::InvalidSubcommand
        | ErrorKind::NoEquals
        | ErrorKind::ValueValidation
        | ErrorKind::TooManyValues
        | ErrorKind::TooFewValues
        | ErrorKind::WrongNumberOfValues
        | ErrorKind::ArgumentConflict
        | ErrorKind::MissingRequiredArgument
        | ErrorKind::MissingSubcommand
        | ErrorKind::InvalidUtf8 => {
            // `err.print()` goes through `anstream`, whose color gating is already right.
            let _ = err.print();
            if matches!(err.kind(), ErrorKind::InvalidSubcommand) {
                let mut stderr = std::io::stderr().lock();
                let _ = writeln!(stderr);
                let _ = writeln!(
                    stderr,
                    "hint: to look up a zsh token, use: zshref docs --key <KEY>"
                );
                let _ = writeln!(
                    stderr,
                    "hint: to fuzzy-search names, use: zshref search --query <QUERY>"
                );
            }
            Ok(2)
        }
        _ => {
            let _ = err.print();
            Ok(1)
        }
    }
}

fn write_to_stdout(err: &clap::Error) -> std::io::Result<()> {
    let rendered = err.render();
    let text = if stdout_wants_color() {
        rendered.ansi().to_string()
    } else {
        rendered.to_string()
    };
    write_stdout(text.as_bytes())
}

fn write_to_stderr(err: &clap::Error) {
    let rendered = err.render();
    let mut stderr = std::io::stderr().lock();
    let _ = if stderr_wants_color() {
        write!(stderr, "{}", rendered.ansi())
    } else {
        write!(stderr, "{rendered}")
    };
}

fn stdout_wants_color() -> bool {
    stream_wants_color(std::io::stdout().is_terminal())
}

fn stderr_wants_color() -> bool {
    stream_wants_color(std::io::stderr().is_terminal())
}

/// Mirrors `anstream::AutoStream`'s color gates: clap's `err.print()` goes
/// through anstream, so the two paths must agree.
fn stream_wants_color(is_terminal: bool) -> bool {
    if env_nonempty("NO_COLOR") {
        return false;
    }
    if env_force_color() {
        return true;
    }
    is_terminal
}

fn env_nonempty(key: &str) -> bool {
    std::env::var_os(key)
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

fn env_force_color() -> bool {
    std::env::var_os("CLICOLOR_FORCE")
        .map(|v| !v.is_empty() && v.to_string_lossy() != "0")
        .unwrap_or(false)
}
