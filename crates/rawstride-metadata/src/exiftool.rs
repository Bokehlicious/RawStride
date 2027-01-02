//! A persistent ExifTool process in `-stay_open` mode.
//!
//! [`ExifTool::version`] asks the running process for its version (ADR 0007 §11: "ExifTool
//! version: at least 12.67, checked at start", from IPTC §5.1); that is the standard's floor.
//! [`MIN_EXIFTOOL_VERSION`] is higher, 13.64 (ADR 0007 §9.7 Q20): 13.64 fixes the misread and the
//! out-of-date checksum the safe write relied on working around (T269), and the safe write (§9)
//! also relies on newer features (`-api ImageHashType`, `ImageDataHash`). The metadata worker asks
//! it each time it starts a process (T94).
//! The catalog's ExifTool runs at below-normal CPU priority on Windows. Its disk reads retain
//! normal priority.

use std::fmt;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use crate::sidecar_write::WriteNote;
use crate::{Error, Result};

/// The ExifTool program started when no copy is found in the program folder; Windows looks for it
/// on PATH.
const EXIFTOOL_ON_PATH: &str = "exiftool";

/// The file name of the ExifTool shipped in the program folder (ADR 0002 §2.5). Its
/// `exiftool_files` folder belongs next to it, as in the Windows package; it is not checked here.
const EXIFTOOL_FILE_NAME: &str = "exiftool.exe";

/// The ExifTool program to start: the full path of `exiftool.exe` in the folder of the running
/// program when that folder holds such a file (the copy shipped with RawStride, ADR 0002 §2.5),
/// otherwise `exiftool` from PATH. Also `exiftool` when the running program's path cannot be
/// found.
pub fn exiftool_program() -> String {
    let exe = std::env::current_exe().ok();
    exiftool_program_in(exe.as_deref().and_then(Path::parent))
}

/// The choice of [`exiftool_program`] for a given program folder. Only a file named
/// `exiftool.exe` counts (not a folder of that name). A path that is not valid Unicode cannot be
/// passed on as text, so it also gives `exiftool` from PATH.
fn exiftool_program_in(folder: Option<&Path>) -> String {
    folder
        .map(|folder| folder.join(EXIFTOOL_FILE_NAME))
        .filter(|path| path.is_file())
        .and_then(|path| path.to_str().map(str::to_string))
        .unwrap_or_else(|| EXIFTOOL_ON_PATH.to_string())
}

/// The error text when `program` could not be started: it names the program and both places
/// ExifTool is looked for (T120).
fn start_error_text(program: &str, error: &std::io::Error) -> String {
    format!(
        "could not start {program}: {error} (ExifTool is looked for in the program folder, then on PATH)"
    )
}

/// How long `Drop` waits for ExifTool to exit on its own before killing it.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

#[cfg(windows)]
fn creation_flags(low_priority: bool) -> u32 {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    CREATE_NO_WINDOW
        | if low_priority {
            BELOW_NORMAL_PRIORITY_CLASS
        } else {
            0
        }
}

/// An ExifTool version as ExifTool prints it with `-ver` (`13.59`). The field order makes the
/// derived order numeric: 12.67 < 13.10.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolVersion {
    pub major: u32,
    pub minor: u32,
}

/// The oldest ExifTool the program writes with (ADR 0007 §11, D9; 13.64 since §9.7 Q20). 13.64
/// fixes the misread and the out-of-date checksum the safe write relied on working around (T269).
pub const MIN_EXIFTOOL_VERSION: ToolVersion = ToolVersion {
    major: 13,
    minor: 64,
};

impl ToolVersion {
    /// Parses the answer to `-ver`: the trimmed text must be two runs of ASCII digits around one
    /// `.` (`13.59`). Anything else (`13`, `13.5.1`, `v13.59`, an empty text) is `None`.
    pub fn parse(text: &str) -> Option<ToolVersion> {
        let (major, minor) = text.trim().split_once('.')?;
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !digits(major) || !digits(minor) {
            return None;
        }
        Some(ToolVersion {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
        })
    }
}

impl fmt::Display for ToolVersion {
    /// `major.minor` with the minor part in two digits (`12.67`, `13.05`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.major, self.minor)
    }
}

/// One running `exiftool -stay_open True -@ -` process. Commands are serialised; wrap it in a
/// `Mutex` to share it between threads.
///
/// After any I/O failure or unexpected exit the request/response stream can no longer be trusted,
/// so the instance is marked broken ([`ExifTool::is_broken`]) and refuses further commands.
/// Callers that need to keep going should drop it and start a new one.
///
/// Dropping an instance asks ExifTool to exit and waits up to two seconds before killing it, so
/// drop it on a worker thread rather than the UI thread.
#[derive(Debug)]
pub struct ExifTool {
    child: Arc<Mutex<Child>>,
    /// `None` only while shutting down: taken in `Drop` so the pipe closes before waiting.
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    /// The lines of standard error, from the thread that reads it. It ends when standard error
    /// does.
    stderr: Receiver<String>,
    seq: u64,
    broken: bool,
    /// The last write started over because another program changed the sidecar, until taken.
    started_over: bool,
    /// How the last write was made, until taken.
    write_note: Option<WriteNote>,
    /// The program and leading arguments it was started with, for [`ExifTool::restart`].
    program: String,
    pre_args: Vec<String>,
    low_priority: bool,
}

/// Cancels a read-only worker's process even while its worker is blocked on a pipe.
#[derive(Debug, Default)]
pub(crate) struct ProcessInterrupt(Mutex<InterruptState>);

#[derive(Debug, Default)]
struct InterruptState {
    stopped: bool,
    child: Weak<Mutex<Child>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ProcessInterrupt {
    pub(crate) fn start(
        &self,
        program: &str,
        pre_args: &[&str],
        low_priority: bool,
    ) -> Result<ExifTool> {
        let mut state = lock(&self.0);
        if state.stopped {
            return Err(Error::ExifTool("The ExifTool worker was stopped.".into()));
        }
        let tool = ExifTool::start_with_priority(program, pre_args, low_priority)?;
        state.child = Arc::downgrade(&tool.child);
        Ok(tool)
    }

    pub(crate) fn interrupt(&self) -> std::io::Result<()> {
        let mut state = lock(&self.0);
        state.stopped = true;
        if let Some(child) = state.child.upgrade() {
            let mut child = lock(&child);
            // Even if the process exits between try_wait and kill, wait confirms its exit.
            if !matches!(child.try_wait(), Ok(Some(_))) {
                let _ = child.kill();
                child.wait()?;
            }
        }
        Ok(())
    }
}

impl ExifTool {
    /// Starts the ExifTool given by [`exiftool_program`]: the copy in the program folder, or
    /// `exiftool` from PATH.
    pub fn start() -> Result<Self> {
        Self::start_with(&exiftool_program(), &[])
    }

    /// Starts ExifTool with an explicit program and leading arguments
    /// (e.g. `("perl", &["/path/to/exiftool"])` in tests).
    pub fn start_with(program: &str, pre_args: &[&str]) -> Result<Self> {
        Self::start_with_priority(program, pre_args, false)
    }

    pub(crate) fn start_with_priority(
        program: &str,
        pre_args: &[&str],
        low_priority: bool,
    ) -> Result<Self> {
        let mut cmd = Command::new(program);
        cmd.args(pre_args)
            .args(["-stay_open", "True", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(creation_flags(low_priority));
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::ExifTool(start_error_text(program, &e)))?;
        let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (stdin, stdout, stderr_pipe) = match pipes {
            (Some(stdin), Some(stdout), Some(stderr)) => (stdin, BufReader::new(stdout), stderr),
            (stdin, stdout, stderr) => {
                let missing = match (&stdin, &stdout) {
                    (None, _) => "stdin",
                    (_, None) => "stdout",
                    _ => "stderr",
                };
                drop((stdin, stdout, stderr));
                let mut message = format!("could not access ExifTool {missing} pipe");
                let kill_error = child.kill().err();
                if let Err(wait_error) = child.wait() {
                    let _ = write!(message, "; failed to wait for ExifTool child: {wait_error}");
                    if let Some(kill_error) = kill_error {
                        let _ = write!(message, "; failed to stop child: {kill_error}");
                    }
                }
                return Err(Error::ExifTool(message));
            }
        };
        let (lines_tx, stderr) = mpsc::channel();
        // From here on `Drop` owns the cleanup of the child process, also on the error path below.
        let tool = Self {
            child: Arc::new(Mutex::new(child)),
            stdin: Some(stdin),
            stdout,
            stderr,
            seq: 0,
            broken: false,
            started_over: false,
            write_note: None,
            program: program.to_string(),
            pre_args: pre_args.iter().map(|arg| arg.to_string()).collect(),
            low_priority,
        };
        std::thread::Builder::new()
            .name("pw-exiftool-stderr".into())
            .spawn(move || send_lines(stderr_pipe, &lines_tx))
            .map_err(|e| Error::ExifTool(format!("could not start ExifTool stderr reader: {e}")))?;
        Ok(tool)
    }

    /// Stops this ExifTool process and starts a new one with the same program and arguments
    /// (T92). Since ADR 0007 §9.7 (Q22; ExifTool 13.64, the lowest version the app writes with)
    /// the safe write no longer restarts: a process that has written a TIFF with an `AgHg`
    /// resource reads TIFFs correctly afterwards (measured in T269; with 13.59 it did not). If the
    /// new process cannot be started this instance is marked broken, so callers that start a new
    /// one when [`ExifTool::is_broken`] do so.
    pub fn restart(&mut self) -> Result<()> {
        let pre_args: Vec<&str> = self.pre_args.iter().map(String::as_str).collect();
        match Self::start_with_priority(&self.program, &pre_args, self.low_priority) {
            Ok(fresh) => {
                // The old process is stopped when it is dropped here.
                *self = fresh;
                Ok(())
            }
            Err(error) => {
                self.broken = true;
                Err(error)
            }
        }
    }

    /// Asks the running process for its version (`-ver`). The last non-empty line of the standard
    /// output (owner's decision in T94) must be accepted by [`ToolVersion::parse`]; otherwise
    /// the answer is an [`Error::ExifTool`] naming that line. Messages on stderr and text before
    /// the version (the test fake's libtest header) do not make a good version unreadable.
    pub fn version(&mut self) -> Result<ToolVersion> {
        let answer = self.execute(&["-ver".to_string()])?;
        let line = version_line(&answer);
        ToolVersion::parse(line)
            .ok_or_else(|| Error::ExifTool(format!("unreadable ExifTool version: {line}")))
    }

    /// True after an I/O failure or unexpected exit; the instance then rejects all commands.
    pub fn is_broken(&self) -> bool {
        self.broken
    }

    /// Notes whether the write under way has started over (ADR 0032 Q-E25).
    pub(crate) fn note_started_over(&mut self, started_over: bool) {
        self.started_over = started_over;
    }

    /// Takes the note of [`ExifTool::note_started_over`]: whether the last write started over.
    pub(crate) fn take_started_over(&mut self) -> bool {
        std::mem::take(&mut self.started_over)
    }

    /// Notes how the write under way was made (ADR 0032 Q-E24, Q-E40).
    pub(crate) fn note_write(&mut self, note: WriteNote) {
        self.write_note = Some(note);
    }

    /// Nothing is noted of the write under way: none has the note of another one.
    pub(crate) fn clear_write_note(&mut self) {
        self.write_note = None;
    }

    /// Takes the note of [`ExifTool::note_write`]: how the last write was made. `None` when it
    /// failed, or was refused before it began.
    pub(crate) fn take_write_note(&mut self) -> Option<WriteNote> {
        self.write_note.take()
    }

    /// Runs one ExifTool command (one argument per element) and returns its standard output.
    /// Warnings and errors printed by ExifTool are appended after a line "--- stderr ---".
    ///
    /// The answer is complete only when both streams have been read up to the command's own line in
    /// each, so a warning is never missed or given with a later command. Output that is not valid
    /// UTF-8 is decoded lossily (U+FFFD) instead of failing, so that both stay in step.
    pub fn execute(&mut self, args: &[String]) -> Result<String> {
        if self.broken {
            return Err(Error::ExifTool(
                "ExifTool process is unusable after an earlier failure".into(),
            ));
        }
        // Validate before writing anything: one argument per line in the -stay_open protocol.
        if args.iter().any(|a| a.contains(['\n', '\r'])) {
            return Err(Error::ExifTool("argument contains a line break".into()));
        }
        self.seq = self.seq.wrapping_add(1);
        // Arguments are passed as UTF-8; tell ExifTool to treat file names the same way.
        let mut cmd = String::from("-charset\nfilename=utf8\n");
        // Before the caller's arguments: ExifTool drops what comes after a bad option, but still
        // writes `{readyN}`.
        let stderr_end = format!("{{stderr-end{}}}", self.seq);
        let _ = writeln!(cmd, "-echo4\n{stderr_end}");
        for a in args {
            cmd.push_str(a);
            cmd.push('\n');
        }
        let _ = writeln!(cmd, "-execute{}", self.seq);

        let answer = self
            .round_trip(&cmd)
            .and_then(|out| Ok((out, self.messages(&stderr_end)?)));
        match answer {
            Ok((mut out, err)) => {
                if !err.is_empty() {
                    out.push_str("--- stderr ---\n");
                    out.push_str(&err);
                }
                Ok(out)
            }
            Err(error) => {
                // A partial response may still be in the pipes; never reuse these streams.
                self.broken = true;
                Err(error)
            }
        }
    }

    /// The lines of standard error up to the line `end`, which is not one of them. Fails when
    /// standard error ends first: what ExifTool warned of is then not known.
    fn messages(&self, end: &str) -> Result<String> {
        let mut messages = String::new();
        loop {
            let Ok(line) = self.stderr.recv() else {
                return Err(exited());
            };
            if line.trim_end() == end {
                return Ok(messages);
            }
            messages.push_str(&line);
            messages.push('\n');
        }
    }

    /// Sends one command and reads standard output up to its `{readyN}` marker.
    fn round_trip(&mut self, cmd: &str) -> Result<String> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| Error::ExifTool("ExifTool input is closed".into()))?;
        stdin.write_all(cmd.as_bytes())?;
        stdin.flush()?;

        let ready = format!("{{ready{}}}", self.seq);
        let mut out = String::new();
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if self.stdout.read_until(b'\n', &mut buf)? == 0 {
                return Err(exited());
            }
            let line = String::from_utf8_lossy(&buf);
            if line.trim_end() == ready {
                return Ok(out);
            }
            out.push_str(&line);
        }
    }
}

fn exited() -> Error {
    Error::ExifTool("ExifTool exited unexpectedly".into())
}

/// Sends each line of `stderr`, without its line end, until it ends, cannot be read or nobody
/// listens.
fn send_lines(stderr: ChildStderr, lines: &Sender<String>) {
    let mut stderr = BufReader::new(stderr);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match stderr.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let line = buf.strip_suffix(b"\n").unwrap_or(&buf);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let line = String::from_utf8_lossy(line).into_owned();
        if lines.send(line).is_err() {
            return;
        }
    }
}

/// The last non-empty line, trimmed, of the standard-output part of an [`ExifTool::execute`]
/// answer (the part before the `--- stderr ---` line), or an empty text when there is none.
fn version_line(answer: &str) -> &str {
    answer
        .lines()
        .take_while(|line| *line != "--- stderr ---")
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .last()
        .unwrap_or("")
}

impl Drop for ExifTool {
    fn drop(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"-stay_open\nFalse\n");
            let _ = stdin.flush();
            // `stdin` is dropped here, so ExifTool also sees end-of-input.
        }
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        loop {
            let status = lock(&self.child).try_wait();
            match status {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(None) | Err(_) => break,
            }
        }
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safe_write::meanwhile_tests::Folder;
    use crate::safe_write::{NoImageCheck, OriginalState, Stage, WriteReport};
    use crate::test_support::{LOG_PREFIX, WARNING_MARKER, fake_exiftool, start_fake};
    use crate::write_plan::WritePlan;

    #[cfg(windows)]
    #[test]
    fn low_priority_keeps_the_no_window_flag() {
        assert_eq!(creation_flags(true), 0x0800_4000);
        assert_eq!(creation_flags(false), 0x0800_0000);
    }

    #[test]
    fn invalid_utf8_output_does_not_desync_the_stream() {
        let mut et = start_fake("invalid-utf8");
        let first = et
            .execute(&["-ver".into()])
            .expect("lossy decoding must not fail");
        assert!(first.contains('\u{FFFD}'), "{first:?}");
        assert!(first.contains("first-only"), "{first:?}");
        let second = et.execute(&["-ver".into()]).expect("second command");
        assert!(
            !second.contains("first-only"),
            "leftover from command 1: {second:?}"
        );
        assert!(second.contains("files updated"), "{second:?}");
        assert!(!et.is_broken());
    }

    #[test]
    fn unexpected_exit_marks_the_instance_broken() {
        let mut et = start_fake("exit-after-first");
        assert!(et.execute(&["-ver".into()]).is_ok());
        assert!(et.execute(&["-ver".into()]).is_err());
        assert!(et.is_broken());
        match et.execute(&["-ver".into()]) {
            Err(Error::ExifTool(m)) => assert!(m.contains("unusable"), "{m}"),
            other => panic!("expected an 'unusable' error, got {other:?}"),
        }
    }

    /// Stops a test that would otherwise wait for ever.
    const ANSWER_LIMIT: Duration = Duration::from_secs(60);

    /// The tool and its answer to `args`.
    #[track_caller]
    fn answer(mut tool: ExifTool, args: &[&str]) -> (ExifTool, Result<String>) {
        let sent: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let (answer_tx, answer_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = tool.execute(&sent);
            let _ = answer_tx.send((tool, result));
        });
        match answer_rx.recv_timeout(ANSWER_LIMIT) {
            Ok(answer) => answer,
            Err(error) => panic!("no answer to {args:?} within {ANSWER_LIMIT:?}: {error}"),
        }
    }

    /// The part of an answer with ExifTool's messages.
    fn messages_of(answer: &str) -> Option<&str> {
        Some(answer.split_once("--- stderr ---\n")?.1)
    }

    #[test]
    fn a_late_warning_is_in_its_own_commands_answer() {
        let (tool, first) = answer(start_fake("late-warnings"), &[WARNING_MARKER]);
        let first = first.unwrap();
        let warning = format!("Warning: {WARNING_MARKER}\n");
        assert_eq!(messages_of(&first), Some(&*warning), "{first:?}");
        let (tool, second) = answer(tool, &["a.xmp"]);
        let second = second.unwrap();
        assert!(second.contains("a.xmp"), "{second:?}");
        assert_eq!(messages_of(&second), None, "{second:?}");
        assert!(!tool.is_broken());
    }

    #[test]
    fn a_copy_with_a_late_warning_is_refused() {
        let folder = Folder::new("late-warning");
        let (raw, start) = (std::fs::read(&folder.raw).unwrap(), b"the sidecar");
        std::fs::write(&folder.sidecar, start).unwrap();
        // The first answer also holds the test harness's own first line.
        let (mut tool, first) = answer(start_fake("late-warnings"), &["-ver"]);
        first.unwrap();
        let mut write = |city: &str| {
            let plan = WritePlan {
                args: vec![format!("-XMP-photoshop:City={city}")],
                ..WritePlan::default()
            };
            tool.write_safely(&folder.raw, &plan, &NoImageCheck, &folder.journal)
        };

        let error = write(WARNING_MARKER).unwrap_err();
        assert_eq!(error.stage, Stage::WriteCopy, "{error}");
        assert_eq!(error.original, OriginalState::Intact, "{error}");
        let warning = format!("Warning: -XMP-photoshop:City={WARNING_MARKER}");
        assert!(error.reason.contains(&warning), "{error}");
        assert_eq!(std::fs::read(&folder.sidecar).unwrap(), start);
        assert_eq!(std::fs::read(&folder.raw).unwrap(), raw);
        folder.assert_clean("the refused write");

        // The warning alone was the reason: the same write without it is made.
        let report = write("Lund");
        assert!(
            matches!(report, Ok(WriteReport::Written { .. })),
            "{report:?}"
        );
    }

    #[test]
    fn standard_error_that_ends_before_its_line_is_a_failure() {
        let (tool, result) = answer(start_fake("exit-before-stderr-end"), &["a.jpg"]);
        match result {
            Err(Error::ExifTool(m)) => assert_eq!(m, "ExifTool exited unexpectedly"),
            other => panic!("expected a failure, got {other:?}"),
        }
        assert!(tool.is_broken());
    }

    #[test]
    fn a_stop_ends_a_command_that_waits_for_standard_error() {
        let folder = TempDir::new("stop-stderr");
        let ready = folder.0.join("ready");
        let (program, mut args) = fake_exiftool("hang-stderr");
        args.push(format!("{LOG_PREFIX}{}", ready.display()));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let interrupt = Arc::new(ProcessInterrupt::default());
        let mut tool = interrupt.start(&program, &args, false).unwrap();

        let (answer_tx, answer_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = tool.execute(&["a.jpg".into()]);
            let _ = answer_tx.send((tool.is_broken(), result));
        });
        let deadline = Instant::now() + ANSWER_LIMIT;
        while !ready.exists() {
            assert!(
                Instant::now() < deadline,
                "the stand-in did not write its ready marker within {ANSWER_LIMIT:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let early = answer_rx.try_recv();
        assert!(
            matches!(early, Err(mpsc::TryRecvError::Empty)),
            "an answer before the stop, without the line on standard error: {early:?}"
        );

        let (stopped_tx, stopped_rx) = mpsc::channel();
        std::thread::spawn(move || stopped_tx.send(interrupt.interrupt()));
        // Shorter than the stand-in's own end, which would end the command too.
        let limit = Duration::from_secs(15);
        let stopped = stopped_rx.recv_timeout(limit);
        assert!(
            matches!(stopped, Ok(Ok(()))),
            "the stop within {limit:?}: {stopped:?}"
        );
        let answer = answer_rx.recv_timeout(limit);
        assert!(
            matches!(answer, Ok((true, Err(Error::ExifTool(_))))),
            "the stopped command's failure within {limit:?}: {answer:?}"
        );
    }

    #[test]
    fn invalid_utf8_on_standard_error_loses_no_warning() {
        let (tool, first) = answer(start_fake("invalid-utf8-warnings"), &["a.jpg"]);
        let first = first.unwrap();
        assert_eq!(
            messages_of(&first),
            Some("Warning: not valid \u{FFFD}\u{FFFD}\nWarning: command 1\n"),
            "{first:?}"
        );
        let (_, second) = answer(tool, &["b.jpg"]);
        let second = second.unwrap();
        assert_eq!(
            messages_of(&second),
            Some("Warning: command 2\n"),
            "{second:?}"
        );
    }

    /// Needs ExifTool on PATH (or `PW_EXIFTOOL_PL`), as the next test.
    #[test]
    fn a_command_with_a_bad_option_is_answered() {
        let tool = crate::sidecar_build::tests::exiftool();
        let (tool, bad) = answer(tool, &["-Y", "a.jpg"]);
        let bad = bad.unwrap();
        assert_eq!(messages_of(&bad), Some("Unknown option -Y\n"), "{bad:?}");
        let (_, next) = answer(tool, &["-ver"]);
        let next = next.unwrap();
        assert!(ToolVersion::parse(&next).is_some(), "{next:?}");
    }

    #[test]
    fn exiftools_warnings_are_each_with_their_own_command() {
        // ExifTool warns when it corrects the name of a property that it writes.
        const WARNED: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
            <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
            <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/'>\
            <dc:Title><rdf:Alt><rdf:li xml:lang='x-default'>T</rdf:li></rdf:Alt></dc:Title>\
            </rdf:Description></rdf:RDF></x:xmpmeta>";
        let folder = TempDir::new("own-warnings");
        let mut tool = crate::sidecar_build::tests::exiftool();
        for round in 0..200 {
            let name = format!("warned{round}.xmp");
            let file = folder.0.join(&name);
            std::fs::write(&file, WARNED).unwrap();
            let file = file.to_string_lossy();
            let copy = folder.0.join(format!("copy{round}.xmp"));
            let copy = copy.to_string_lossy();
            let (next, warned) = answer(tool, &["-XMP-dc:Title=x", "-o", &copy, &file]);
            let warned = warned.unwrap();
            assert!(warned.contains("1 image files created"), "{warned:?}");
            let messages = messages_of(&warned).unwrap_or_default();
            assert_eq!(messages.lines().count(), 1, "{round}: {warned:?}");
            assert!(
                messages.starts_with("Warning: ") && messages.contains(&name),
                "{round}: {warned:?}"
            );
            let (next, clean) = answer(next, &["-FileType", &copy]);
            let clean = clean.unwrap();
            assert!(clean.contains("XMP"), "{round}: {clean:?}");
            assert_eq!(messages_of(&clean), None, "{round}: {clean:?}");
            tool = next;
        }
    }

    #[test]
    fn line_breaks_are_rejected_without_breaking_the_instance() {
        let mut et = start_fake("normal");
        assert!(et.execute(&["a\rb".into()]).is_err());
        assert!(et.execute(&["a\nb".into()]).is_err());
        assert!(!et.is_broken());
        assert!(et.execute(&["-ver".into()]).is_ok());
    }

    #[test]
    fn restart_starts_a_new_process_that_answers() {
        let mut et = start_fake("normal");
        assert!(et.execute(&["-ver".into()]).is_ok());
        let first = lock(&et.child).id();
        assert!(et.restart().is_ok());
        assert_ne!(lock(&et.child).id(), first);
        assert!(!et.is_broken());
        assert!(et.execute(&["-ver".into()]).is_ok());
    }

    #[test]
    fn restart_brings_a_broken_instance_back() {
        let mut et = start_fake("exit-after-first");
        assert!(et.execute(&["-ver".into()]).is_ok());
        assert!(et.execute(&["-ver".into()]).is_err());
        assert!(et.is_broken());
        assert!(et.restart().is_ok());
        assert!(!et.is_broken());
        assert!(et.execute(&["-ver".into()]).is_ok());
    }

    #[test]
    fn a_failed_restart_marks_the_instance_broken() {
        let mut et = start_fake("normal");
        et.program = "pw-no-such-exiftool-program".to_string();
        assert!(et.restart().is_err());
        assert!(et.is_broken());
        assert!(et.execute(&["-ver".into()]).is_err());
    }

    /// A temporary folder for one test, removed at the end.
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!(
                "rawstride-metadata-exiftool-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create the temporary folder");
            TempDir(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_exiftool_exe_in_the_program_folder_is_chosen() {
        let folder = TempDir::new("with-exe");
        let exe = folder.0.join("exiftool.exe");
        std::fs::write(&exe, b"not really a program").expect("write exiftool.exe");
        assert_eq!(
            exiftool_program_in(Some(&folder.0)),
            exe.to_str().expect("a Unicode temporary path")
        );
    }

    #[test]
    fn a_program_folder_without_exiftool_exe_gives_exiftool_on_path() {
        let folder = TempDir::new("without-exe");
        assert_eq!(exiftool_program_in(Some(&folder.0)), "exiftool");
    }

    #[test]
    fn no_program_folder_gives_exiftool_on_path() {
        assert_eq!(exiftool_program_in(None), "exiftool");
    }

    #[test]
    fn a_folder_named_exiftool_exe_is_not_chosen() {
        let folder = TempDir::new("exe-folder");
        std::fs::create_dir_all(folder.0.join("exiftool.exe")).expect("create the folder");
        assert_eq!(exiftool_program_in(Some(&folder.0)), "exiftool");
    }

    #[test]
    fn the_start_error_names_the_program_and_both_places() {
        let program = "pw-no-such-exiftool-program";
        match ExifTool::start_with(program, &[]) {
            Err(Error::ExifTool(message)) => {
                assert!(
                    message.starts_with("could not start pw-no-such-exiftool-program: "),
                    "{message}"
                );
                assert!(
                    message
                        .ends_with("(ExifTool is looked for in the program folder, then on PATH)"),
                    "{message}"
                );
            }
            other => panic!("expected a start error, got {other:?}"),
        }
    }

    fn version(major: u32, minor: u32) -> ToolVersion {
        ToolVersion { major, minor }
    }

    #[test]
    fn a_version_is_two_runs_of_digits_around_one_dot() {
        assert_eq!(ToolVersion::parse("13.59"), Some(version(13, 59)));
        assert_eq!(ToolVersion::parse("12.67"), Some(version(12, 67)));
        assert_eq!(ToolVersion::parse("  13.59 "), Some(version(13, 59)));
        assert_eq!(ToolVersion::parse("13.59\n"), Some(version(13, 59)));
        assert_eq!(ToolVersion::parse("\r\n 12.40\r\n"), Some(version(12, 40)));
    }

    #[test]
    fn other_version_texts_are_not_accepted() {
        for text in [
            "13", "13.5.1", "v13.59", "", " \n", "13.", ".59", "13.5a", "1 3.59", "13,59",
        ] {
            assert_eq!(ToolVersion::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn versions_are_ordered_by_number() {
        assert!(version(12, 66) < version(12, 67));
        assert!(version(12, 67) < version(13, 0));
        assert!(version(12, 99) < version(13, 0));
        assert!(version(12, 67) < version(13, 10));
        assert_eq!(MIN_EXIFTOOL_VERSION, version(13, 64));
    }

    /// ADR 0007 §9.7 Q20 (T271): 13.63 is too old to write with, 13.64 is not.
    #[test]
    fn writes_need_at_least_13_64() {
        assert!(version(13, 63) < MIN_EXIFTOOL_VERSION);
        assert!(version(13, 64) >= MIN_EXIFTOOL_VERSION);
    }

    #[test]
    fn a_version_is_shown_with_a_two_digit_minor_part() {
        assert_eq!(version(13, 5).to_string(), "13.05");
        assert_eq!(version(12, 67).to_string(), "12.67");
        assert_eq!(MIN_EXIFTOOL_VERSION.to_string(), "13.64");
    }

    #[test]
    fn the_version_is_the_last_line_of_standard_output() {
        assert_eq!(version_line("13.59\n"), "13.59");
        assert_eq!(version_line("\nrunning 1 test\n13.59\n"), "13.59");
        assert_eq!(
            version_line("13.59\n--- stderr ---\nWarning: something\n"),
            "13.59"
        );
        assert_eq!(version_line("abc\n\n  \n"), "abc");
        assert_eq!(version_line(""), "");
        assert_eq!(version_line("--- stderr ---\n13.59\n"), "");
    }

    #[test]
    fn version_asks_the_process() {
        let mut et = start_fake("version=13.59");
        assert_eq!(et.version().ok(), Some(version(13, 59)));
    }

    #[test]
    fn an_unreadable_version_answer_is_an_error() {
        let mut et = start_fake("version=abc");
        match et.version() {
            Err(Error::ExifTool(m)) => assert_eq!(m, "unreadable ExifTool version: abc"),
            other => panic!("expected an unreadable version, got {other:?}"),
        }
        assert!(!et.is_broken());
    }

    #[test]
    fn drop_kills_a_process_that_ignores_the_stop_request() {
        let mut et = start_fake("hang");
        assert!(et.execute(&["-ver".into()]).is_ok());
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::spawn(move || {
            drop(et);
            let _ = done_tx.send(());
        });
        assert!(
            done_rx
                .recv_timeout(SHUTDOWN_TIMEOUT + Duration::from_secs(10))
                .is_ok(),
            "Drop did not return"
        );
    }
}
