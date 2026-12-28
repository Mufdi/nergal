use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, ExitStatus, Output, Stdio};

pub use imp::*;

/// A `git` command that only offers the calls the read deadline covers. There is no `DerefMut`,
/// so reaching `spawn` or `wait` is a compile error instead of a process nothing ends.
pub(crate) struct Git(Command);

impl Git {
    pub(super) fn new(command: Command) -> Self {
        Self(command)
    }

    pub fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.0.arg(arg);
        self
    }

    pub fn args<I>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator,
        I::Item: AsRef<OsStr>,
    {
        self.0.args(args);
        self
    }

    pub fn current_dir(&mut self, dir: impl AsRef<Path>) -> &mut Self {
        self.0.current_dir(dir);
        self
    }

    #[cfg(not(target_os = "linux"))]
    pub fn env(&mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.0.env(key, value);
        self
    }

    pub fn output(&mut self) -> std::io::Result<Output> {
        output_of(&mut self.0)
    }

    pub fn status(&mut self) -> std::io::Result<ExitStatus> {
        if in_read() {
            output_of(&mut self.0).map(|out| out.status)
        } else {
            self.0.status()
        }
    }

    /// Refused inside a read, whose runner gives its processes no input.
    pub fn output_with_input(&mut self, input: &[u8]) -> std::io::Result<Output> {
        use std::io::Write;
        if in_read() {
            return Err(std::io::ErrorKind::Unsupported.into());
        }
        let mut child = self
            .0
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take();
        // Git answers while it reads, so writing on this thread could fill both pipes and block.
        std::thread::scope(|scope| {
            scope.spawn(move || {
                if let Some(mut stdin) = stdin {
                    // A git that stopped early shows in its exit status.
                    let _ = stdin.write_all(input);
                }
            });
            child.wait_with_output()
        })
    }
}

impl std::ops::Deref for Git {
    type Target = Command;

    fn deref(&self) -> &Command {
        &self.0
    }
}

#[cfg(unix)]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::io::{self, Read};
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, ExitStatus, Output, Stdio};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const TERM_GRACE: Duration = Duration::from_secs(2);
    const DRAIN_LIMIT: Duration = Duration::from_secs(1);

    #[derive(Debug, Clone)]
    pub(crate) struct Active {
        pub at: Instant,
        cut: Rc<Cell<bool>>,
    }

    impl Active {
        pub fn until(at: Instant) -> Self {
            Self {
                at,
                cut: Rc::default(),
            }
        }
    }

    thread_local! {
        static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
    }

    /// While alive, every `git` and `gh` process started from this thread through the runner
    /// ends at the deadline.
    pub struct ReadDeadline {
        active: Active,
        previous: Option<Active>,
    }

    impl ReadDeadline {
        pub fn install(at: Instant) -> Self {
            let active = Active::until(at);
            let previous = ACTIVE.with(|slot| slot.borrow_mut().replace(active.clone()));
            Self { active, previous }
        }

        /// Whether any process was ended or refused: its caller may have swallowed the error.
        pub fn was_cut(&self) -> bool {
            self.active.cut.get()
        }
    }

    impl Drop for ReadDeadline {
        fn drop(&mut self) {
            let previous = self.previous.take();
            ACTIVE.with(|slot| *slot.borrow_mut() = previous);
        }
    }

    pub(crate) fn current() -> Option<Active> {
        ACTIVE.with(|slot| slot.borrow().clone())
    }

    pub(crate) fn in_read() -> bool {
        current().is_some()
    }

    pub(crate) fn output_of(command: &mut Command) -> io::Result<Output> {
        let Some(read) = current() else {
            return command.output();
        };
        let run = run(command, &read, read.at, usize::MAX)?;
        match run.status {
            Some(status) => Ok(Output {
                status,
                stdout: run.stdout,
                stderr: run.stderr,
            }),
            None => Err(io::ErrorKind::TimedOut.into()),
        }
    }

    /// `status` is `None` when the deadline cut the process or kept it from starting.
    #[derive(Default)]
    pub(crate) struct Run {
        pub status: Option<ExitStatus>,
        pub stdout: Vec<u8>,
        pub stderr: Vec<u8>,
    }

    pub(crate) fn run(
        command: &mut Command,
        read: &Active,
        until: Instant,
        head_cap: usize,
    ) -> io::Result<Run> {
        if Instant::now() >= until {
            read.cut.set(true);
            return Ok(Run::default());
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: setsid is async-signal-safe and touches no memory of the forked child.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let mut pipes = match Pipes::read(&mut child, head_cap) {
            Ok(pipes) => pipes,
            Err(error) => {
                kill_group(child.id(), libc::SIGKILL);
                child.wait()?;
                return Err(error);
            }
        };

        // The leader is reaped only after both pipes ended, so every signal is sent while its
        // process id, which names the group, cannot belong to anyone else.
        let mut status = None;
        if pipes.drain(until) {
            loop {
                status = child.try_wait()?;
                if status.is_some() || Instant::now() >= until {
                    break;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
        }
        if status.is_none() {
            read.cut.set(true);
            kill_group(child.id(), libc::SIGTERM);
            pipes.drain(Instant::now() + TERM_GRACE);
            kill_group(child.id(), libc::SIGKILL);
            child.wait()?;
            pipes.drain(Instant::now() + DRAIN_LIMIT);
        }
        if let Some(error) = pipes.error.take() {
            return Err(error);
        }
        Ok(Run {
            status,
            stdout: std::mem::take(&mut pipes.stdout),
            stderr: std::mem::take(&mut pipes.stderr),
        })
    }

    pub(crate) fn kill_group(pid: u32, signal: libc::c_int) {
        // A group id of 0 or 1 would reach this process's own group or every process.
        if let Ok(pgid) = i32::try_from(pid)
            && pgid > 1
        {
            unsafe { libc::kill(-pgid, signal) };
        }
    }

    enum Stream {
        Out,
        Err,
    }

    struct Pipes {
        done: mpsc::Receiver<(Stream, io::Result<Vec<u8>>)>,
        abandoned: Arc<AtomicBool>,
        open: u8,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        error: Option<io::Error>,
    }

    impl Pipes {
        fn read(child: &mut Child, head_cap: usize) -> io::Result<Self> {
            let (tx, done) = mpsc::channel();
            let abandoned = Arc::new(AtomicBool::new(false));
            let mut open = 0;
            if let Some(source) = child.stdout.take() {
                spawn_reader(source, head_cap, Stream::Out, &tx, &abandoned)?;
                open += 1;
            }
            if let Some(source) = child.stderr.take() {
                spawn_reader(source, head_cap, Stream::Err, &tx, &abandoned)?;
                open += 1;
            }
            Ok(Self {
                done,
                abandoned,
                open,
                stdout: Vec::new(),
                stderr: Vec::new(),
                error: None,
            })
        }

        fn drain(&mut self, until: Instant) -> bool {
            while self.open > 0 {
                let left = until.saturating_duration_since(Instant::now());
                let Ok((stream, read)) = self.done.recv_timeout(left) else {
                    break;
                };
                self.open -= 1;
                match (stream, read) {
                    (Stream::Out, Ok(bytes)) => self.stdout = bytes,
                    (Stream::Err, Ok(bytes)) => self.stderr = bytes,
                    (_, Err(error)) => self.error = Some(error),
                }
            }
            self.open == 0
        }
    }

    impl Drop for Pipes {
        fn drop(&mut self) {
            self.abandoned.store(true, Ordering::Relaxed);
        }
    }

    fn spawn_reader(
        mut source: impl Read + Send + 'static,
        head_cap: usize,
        stream: Stream,
        tx: &mpsc::Sender<(Stream, io::Result<Vec<u8>>)>,
        abandoned: &Arc<AtomicBool>,
    ) -> io::Result<()> {
        let (tx, abandoned) = (tx.clone(), abandoned.clone());
        // `thread::spawn` panics when the system has no thread left, and a panic ends the app.
        std::thread::Builder::new().spawn(move || {
            let mut head = Vec::new();
            let mut buf = [0u8; 4096];
            // A process that left the group can write for ever; dropping the pipe ends that.
            let read = loop {
                match source.read(&mut buf) {
                    Ok(0) => break Ok(head),
                    Ok(_) if abandoned.load(Ordering::Relaxed) => return,
                    Ok(n) => {
                        let room = head_cap.saturating_sub(head.len());
                        head.extend_from_slice(&buf[..n.min(room)]);
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => break Err(e),
                }
            };
            let _ = tx.send((stream, read));
        })?;
        Ok(())
    }
}

#[cfg(not(unix))]
mod imp {
    use std::process::{Command, Output};
    use std::time::Instant;

    /// Ending a process tree needs process groups, so a read keeps its processes here.
    pub struct ReadDeadline;

    impl ReadDeadline {
        pub fn install(_at: Instant) -> Self {
            Self
        }

        pub fn was_cut(&self) -> bool {
            false
        }
    }

    pub(crate) fn in_read() -> bool {
        false
    }

    pub(crate) fn output_of(command: &mut Command) -> std::io::Result<Output> {
        command.output()
    }
}
