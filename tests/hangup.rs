//! Closing the terminal must end the game, even when the hang-up's single
//! SIGHUP can't: crossterm's input loop spins on end-of-file and the event
//! loop never sees the stop flag, so only the hang-up watcher can exit.
#![cfg(unix)]

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The game as session leader on a fresh terminal, as `exec tudoku` or a
/// terminal profile that runs it directly would have it: no shell to pass on
/// a second SIGHUP when the window closes.
#[test]
fn exits_when_its_terminal_closes() {
    let (mut child, master, _seen, _home) = start_game();
    drop(master); // the window closes
    let closed = Instant::now();
    while closed.elapsed() < Duration::from_secs(5) {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "exit status {status}");
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    panic!("still running 5 s after its terminal closed");
}

/// Two SIGTERMs close together are one request to stop: the second must not
/// cut the clean exit short.
#[test]
fn two_signals_in_a_row_still_leave_cleanly() {
    let (child, master, seen, _home) = start_game();
    signal_and_expect_clean_exit(child, master, seen, libc::SIGTERM, 2);
}

#[test]
fn one_interrupt_leaves_cleanly() {
    let (child, master, seen, _home) = start_game();
    signal_and_expect_clean_exit(child, master, seen, libc::SIGINT, 1);
}

/// Send `signal` `times` times, 50 ms apart, then wait up to 3 s for a
/// successful exit that has left the alternate screen.
fn signal_and_expect_clean_exit(
    mut child: Child,
    mut master: File,
    mut seen: Vec<u8>,
    signal: libc::c_int,
    times: u32,
) {
    for i in 0..times {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        // SAFETY: kill on the pid of our own live child.
        let r = unsafe { libc::kill(child.id() as libc::pid_t, signal) };
        assert_eq!(r, 0, "kill: {}", io::Error::last_os_error());
    }
    let sent = Instant::now();
    let mut buf = [0; 4096];
    let status = loop {
        match master.read(&mut buf) {
            Ok(n) if n > 0 => seen.extend_from_slice(&buf[..n]),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            // Linux reports EIO once the game's side has closed.
            Err(e) if e.raw_os_error() == Some(libc::EIO) => {}
            Err(e) => panic!("reading the terminal: {e}"),
        }
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if sent.elapsed() > Duration::from_secs(3) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("still running 3 s after the signal");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // Whatever the game wrote on its way out is still in the pty.
    while let Ok(n) = master.read(&mut buf) {
        if n == 0 {
            break;
        }
        seen.extend_from_slice(&buf[..n]);
    }
    assert!(status.success(), "exit status {status}");
    assert!(
        seen.windows(8).any(|w| w == b"\x1b[?1049l"),
        "the alternate screen was left on: {seen:?}"
    );
}

/// Start the game on a pty of its own and wait for its first frame. Returns
/// the child, the terminal's side, the output so far, and the temporary
/// data directory (keep it alive: the game saves there, never to the real
/// one).
fn start_game() -> (Child, File, Vec<u8>, tempfile::TempDir) {
    let (mut master, slave) = open_pty(45, 120);
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_tudoku"));
    command
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path())
        .stdin(Stdio::from(slave.try_clone().unwrap()))
        .stdout(Stdio::from(slave.try_clone().unwrap()))
        .stderr(Stdio::from(slave));
    // SAFETY: setsid and ioctl are async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            // A session of its own, with the terminal as its controlling one.
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().unwrap();
    drop(command); // the parent's copies of the terminal's game side

    // Wait for the first frame to finish, so the game is up and watching.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    let mut last_output = Instant::now();
    let mut buf = [0; 4096];
    loop {
        match master.read(&mut buf) {
            Ok(n) if n > 0 => {
                seen.extend_from_slice(&buf[..n]);
                last_output = Instant::now();
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => panic!("reading the terminal: {e}"),
        }
        let drawn = seen.windows(8).any(|w| w == b"\x1b[?1049h") && seen.len() > 1000;
        if drawn && last_output.elapsed() > Duration::from_millis(300) {
            break;
        }
        assert!(Instant::now() < deadline, "no first frame: {seen:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    (child, master, seen, home)
}

/// A pseudo-terminal of the given size: the terminal's side, non-blocking,
/// and the game's side. Neither is inherited by children unless passed on.
fn open_pty(rows: u16, cols: u16) -> (File, OwnedFd) {
    let (mut master, mut slave) = (-1, -1);
    let mut size = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: valid out-pointers; no name wanted, default termios.
    let r = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    };
    assert_eq!(r, 0, "openpty: {}", io::Error::last_os_error());
    // SAFETY: openpty just opened both, and nothing else owns them.
    let (master, slave) = unsafe { (OwnedFd::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
    for fd in [&master, &slave] {
        // SAFETY: fcntl on a descriptor we own.
        unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    // SAFETY: as above.
    unsafe {
        let flags = libc::fcntl(master.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(master.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
    (File::from(master), slave)
}
