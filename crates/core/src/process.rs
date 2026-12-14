//! Running another program: never on the UI thread, never hanging (a timeout, after which it is
//! stopped).

use std::io;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, mpsc};
use std::time::Duration;

/// Held while a child starts: oyez starts its children one at a time. macOS has no `pipe2`, so
/// a pipe made for a child (its output, or the one `fork` reports a failed `exec` on) is open to
/// every child for a moment before it is marked close-on-exec: one another thread starts in that
/// moment holds it too, and whoever reads that pipe waits until that child ends (a pane's shell, a
/// hook: minutes, or for as long as the app runs).
pub fn spawning() -> MutexGuard<'static, ()> {
    static SPAWNING: Mutex<()> = Mutex::new(());
    SPAWNING.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `command` started, holding `spawning`.
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    let _spawning = spawning();
    command.spawn()
}

/// A terminal for a program to write to, `columns` wide: the end oyez reads, and the end the
/// program writes to (its output and its errors). Both close on `exec`, made so holding
/// `spawning`: no other child keeps them open (a program's output would never end).
pub fn terminal(columns: u16) -> io::Result<(std::fs::File, std::os::fd::OwnedFd)> {
    use std::os::fd::{FromRawFd, OwnedFd};
    #[repr(C)]
    struct WinSize {
        rows: u16,
        columns: u16,
        x_pixels: u16,
        y_pixels: u16,
    }
    unsafe extern "C" {
        fn openpty(main: *mut i32, other: *mut i32, name: *mut u8, termios: *const u8, size: *const WinSize) -> i32;
        fn fcntl(fd: i32, command: i32, ...) -> i32;
    }
    const F_SETFD: i32 = 2;
    const FD_CLOEXEC: i32 = 1;
    let size = WinSize { rows: 24, columns, x_pixels: 0, y_pixels: 0 };
    let (mut main, mut other) = (-1, -1);
    let _spawning = spawning();
    // SAFETY: two descriptors written by `openpty`, owned from here on; no name or modes asked.
    let made = unsafe { openpty(&mut main, &mut other, std::ptr::null_mut(), std::ptr::null(), &size) };
    if made != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the descriptors `openpty` just made, each owned once.
    let (main, other) = unsafe { (std::fs::File::from_raw_fd(main), OwnedFd::from_raw_fd(other)) };
    for fd in [std::os::fd::AsRawFd::as_raw_fd(&main), std::os::fd::AsRawFd::as_raw_fd(&other)] {
        // SAFETY: a flag set on a descriptor owned above.
        if unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) } == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok((main, other))
}

/// `command` run to its end with no input, its output and errors gathered.
pub fn output(command: &mut Command) -> io::Result<Output> {
    spawn(command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?.wait_with_output()
}

/// Runs `command` with no input, its output gathered; stopped, and `None`, past `timeout`.
pub fn output_within(command: Command, timeout: Duration) -> std::io::Result<Option<Output>> {
    output_given(command, None, timeout)
}

/// As `output_within`, `command` in a process group of its own, stopped whole past `timeout`:
/// what it started goes with it (Homebrew's own programs, when oyez updates).
pub fn output_within_group(mut command: Command, timeout: Duration) -> std::io::Result<Option<Output>> {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    run_within(command, None, timeout, true)
}

/// `output_within`, `input` written to the program as it runs (on a thread of its own, so a
/// program that answers as it reads never waits on us).
pub fn output_given(command: Command, input: Option<Vec<u8>>, timeout: Duration) -> std::io::Result<Option<Output>> {
    run_within(command, input, timeout, false)
}

/// `output_given`; past `timeout`, the program stopped, or its whole group when it leads one.
fn run_within(
    mut command: Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
    group: bool,
) -> std::io::Result<Option<Output>> {
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = spawn(command.stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    if let (Some(input), Some(mut writing)) = (input, child.stdin.take()) {
        std::thread::spawn(move || {
            use std::io::Write;
            // Closed when done: the program reads to its end.
            let _ = writing.write_all(&input);
        });
    }
    let id = child.id();
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(child.wait_with_output());
    });
    match receive.recv_timeout(timeout) {
        Ok(output) => output.map(Some),
        Err(_) => {
            let target = if group { format!("-{id}") } else { id.to_string() };
            let _ = output(Command::new("kill").args(["--", &target]));
            Ok(None)
        }
    }
}

/// Runs the system's `curl` with `args` after its usual ones (fail on an HTTP error, say only
/// errors, follow redirects), never prompting: what it wrote, or why not as `curl_said` says.
pub fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let ran =
        output(Command::new("/usr/bin/curl").args(["--fail", "--silent", "--show-error", "--location"]).args(args))
            .map_err(|e| format!("cannot run curl: {e}"))?;
    match ran.status.success() {
        true => Ok(ran.stdout),
        false => Err(curl_said(&String::from_utf8_lossy(&ran.stderr))),
    }
}

/// Why curl failed, in its own words without its name and number:
/// `curl: (6) Could not resolve host: oyez.sh` says `Could not resolve host: oyez.sh`.
pub fn curl_said(stderr: &str) -> String {
    let line = stderr.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let line = line.strip_prefix("curl: ").unwrap_or(line);
    let line = match line.strip_prefix('(').and_then(|rest| rest.split_once(") ")) {
        Some((code, rest)) if code.bytes().all(|byte| byte.is_ascii_digit()) => rest,
        _ => line,
    };
    match line {
        "" => "curl failed".to_string(),
        line => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_past_its_time_is_stopped_with_all_it_started() {
        let dir = std::env::temp_dir().join(format!("oyez-group-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pid = dir.join("pid");
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(format!("sleep 30 & echo $! > {}; wait", pid.display()));
        let ran = output_within_group(command, Duration::from_millis(300)).unwrap();
        assert!(ran.is_none(), "past its time");
        let started = std::fs::read_to_string(&pid).unwrap().trim().to_string();
        let alive = || output(Command::new("kill").args(["-0", &started])).is_ok_and(|ran| ran.status.success());
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while alive() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!alive(), "what it started is stopped too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn curl_says_why_in_its_own_words() {
        assert_eq!(curl_said("curl: (6) Could not resolve host: oyez.sh\n"), "Could not resolve host: oyez.sh");
        assert_eq!(
            curl_said("curl: (22) The requested URL returned error: 404\nmore\n"),
            "The requested URL returned error: 404"
        );
        assert_eq!(curl_said("something else"), "something else");
        assert_eq!(curl_said(""), "curl failed");
    }

    #[test]
    fn a_child_starts_only_while_no_other_is_starting() {
        let starting = spawning();
        let (done, finished) = mpsc::channel();
        let other = std::thread::spawn(move || done.send(output(&mut Command::new("true")).unwrap().status.success()));
        let waited = finished.recv_timeout(Duration::from_millis(200));
        drop(starting);
        assert!(waited.is_err(), "it waits while another starts");
        assert!(finished.recv().unwrap());
        other.join().unwrap().unwrap();
    }
}
