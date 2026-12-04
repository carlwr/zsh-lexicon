//! Ending early (`dev-docs/cli-policy.md`): a reader gone from stdout or
//! stderr, or a termination signal, ends the process non-`0` with nothing
//! printed; any other failed write is reported.

use std::io::Write;
use std::process::{Command, ExitStatus, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_zshref");

#[derive(Clone, Copy, Debug)]
enum Gone {
    Stdout,
    Stderr,
}

/// binary, args, the stream whose reader is gone, stdin
type Case = (&'static str, &'static [&'static str], Gone, &'static str);

/// One per write path.
const CASES: &[Case] = &[
    (BIN, &["docs", "--key=echo"], Gone::Stdout, ""),
    (BIN, &[], Gone::Stdout, ""), // bare: help
    (BIN, &["--version"], Gone::Stdout, ""),
    (BIN, &["completions", "zsh"], Gone::Stdout, ""),
    (BIN, &["batch"], Gone::Stdout, "{\"tool\":\"zsh_list\"}\n"),
    (BIN, &["docs"], Gone::Stderr, ""),
];

#[cfg(feature = "mcp")]
const MCP_CASES: &[Case] = {
    const MCP: &str = env!("CARGO_BIN_EXE_zshref-mcp");
    &[
        (MCP, &["--help"], Gone::Stdout, ""),
        (MCP, &["--version"], Gone::Stdout, ""),
        (MCP, &["--bogus"], Gone::Stderr, ""),
    ]
};
#[cfg(not(feature = "mcp"))]
const MCP_CASES: &[Case] = &[];

/// The `gone` stream is a pipe whose read end closed before the spawn: the
/// first write there finds no reader, whatever the output size.
fn run_reader_gone(&(bin, args, gone, stdin): &Case) -> Output {
    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(reader);
    let (stdout, stderr) = match gone {
        Gone::Stdout => (Stdio::from(writer), Stdio::piped()),
        Gone::Stderr => (Stdio::piped(), Stdio::from(writer)),
    };
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .expect("spawn");
    // A child already gone refuses the write; its status is what counts.
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes());
    child.wait_with_output().expect("wait")
}

/// Unix: killed by `SIGPIPE`, as C tools are.
fn assert_reader_gone_status(status: ExitStatus, what: &str) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(libc::SIGPIPE), "{what}: {status:?}");
    }
    #[cfg(not(unix))]
    assert!(!status.success(), "{what}: {status:?}");
}

#[test]
fn reader_gone_ends_by_sigpipe_printing_nothing() {
    for case in CASES.iter().chain(MCP_CASES) {
        let (bin, args, gone, _) = case;
        let name = std::path::Path::new(bin).file_stem().unwrap().display();
        let what = format!("{name} {args:?}, {gone:?} gone");
        let out = run_reader_gone(case);
        assert_reader_gone_status(out.status, &what);
        let other = match gone {
            Gone::Stdout => &out.stderr,
            Gone::Stderr => &out.stdout,
        };
        let other = String::from_utf8_lossy(other);
        assert!(other.is_empty(), "{what}: printed {other:?}");
    }
}

/// Disk full. Not a read-only stdout: std treats the `EBADF` as a closed
/// stream and drops the write.
#[cfg(target_os = "linux")]
#[test]
fn other_write_failure_is_reported() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("open /dev/full");
    let out = Command::new(BIN)
        .args(["docs", "--key=echo"])
        .stdout(full)
        .output()
        .expect("spawn");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.starts_with("zshref: "), "{stderr}");
}

/// No handler: each signal ends the process as itself, silently — a shell
/// stops a script on Ctrl-C only then, not on an exit code.
///
/// Untested on Windows: a Ctrl-C there reaches every process on the console,
/// the test runner included. Nothing installs a console-control handler (no
/// tokio `signal` feature), so the default ends the process.
#[cfg(unix)]
#[test]
fn termination_signal_ends_the_process_as_itself() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    for sig in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let mut cmd = Command::new(BIN);
        // `batch` waits on stdin, held open until after the signal.
        cmd.arg("batch")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: `signal` is async-signal-safe. The default action at exec,
        // as in a foreground job, whatever this test process inherited.
        unsafe {
            cmd.pre_exec(move || {
                libc::signal(sig, libc::SIG_DFL);
                Ok(())
            });
        }
        let child = cmd.spawn().expect("spawn");
        let pid = libc::pid_t::try_from(child.id()).expect("pid");
        // SAFETY: our own child, not yet reaped.
        assert_eq!(unsafe { libc::kill(pid, sig) }, 0, "kill {sig}");
        let out = child.wait_with_output().expect("wait");
        assert_eq!(out.status.signal(), Some(sig), "{:?}", out.status);
        assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    }
}
