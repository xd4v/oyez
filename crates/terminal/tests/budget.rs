//! The terminal's budgets (docs/plans/execution-plan.md), measured through a real PTY. Run in an
//! optimized build:
//!
//! `cargo test --release -p oyez-terminal --test budget -- --ignored --nocapture --test-threads 1`
//!
//! These measure the session (PTY, parsing, frames). Drawing comes on top of the keystroke number;
//! `OYEZ_FRAME_LOG=1` in the app prints what each frame costs. CI's runners are noisier than a
//! developer's Mac, so CI sets `OYEZ_BUDGET_FACTOR=2` for the keystroke budget; throughput is
//! measured against the same machine's own PTY ceiling and needs no allowance.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{Thread, sleep};
use std::time::{Duration, Instant};

use oyez_terminal::screen::Palette;
use oyez_terminal::session::{Options, Session};
use oyez_terminal::size::GridSize;
use oyez_terminal::wakeup::Wakeup;

const PALETTE: Palette = Palette { ansi: [0; 16], foreground: 0xffffff, background: 0, dim_foreground: 0x888888 };

fn session(program: &str, args: &[&str]) -> Session {
    session_with(program, args, GridSize { columns: 120, lines: 40 }, true)
}

fn session_with(program: &str, args: &[&str], size: GridSize, glances: bool) -> Session {
    Session::spawn(Options {
        program: Some((program.into(), args.iter().map(|a| a.to_string()).collect())),
        working_directory: None,
        env: HashMap::new(),
        size,
        cell_width: 7,
        cell_height: 20,
        scrollback: 10_000,
        restore: Vec::new(),
        palette: PALETTE,
        glances,
        earlier: Vec::new(),
    })
    .unwrap()
}

/// Whether any row in this frame shows `needle`.
fn frame_shows(session: &Session, needle: &str) -> bool {
    session.frame().rows.iter().any(|(_, runs)| runs.iter().any(|run| run.text.contains(needle)))
}

/// Waits for the session's wake-up on this thread, as the app's task waits for it.
fn wait(wakeup: &Wakeup) -> bool {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut wait = std::pin::pin!(wakeup.wait());
    if let Poll::Ready(open) = wait.as_mut().poll(&mut Context::from_waker(&waker)) {
        return open;
    }
    // Returns either way, so the caller's deadline is always checked.
    std::thread::park_timeout(Duration::from_millis(100));
    true
}

/// Writes a key, then, the way the app does, waits for each wake-up and takes one frame, until the
/// key is on screen: the time a keystroke takes to reach the grid.
fn echo_time(session: &Session, key: &str) -> Duration {
    let wakeup = session.wakeup();
    let start = Instant::now();
    session.write(key.as_bytes().to_vec());
    while !frame_shows(session, key) {
        assert!(start.elapsed() < Duration::from_secs(5), "`{key}` never came back");
        wait(&wakeup);
    }
    start.elapsed()
}

fn percentile(samples: &mut [Duration], p: f64) -> Duration {
    samples.sort();
    samples[((samples.len() - 1) as f64 * p).round() as usize]
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn a_keystroke_reaches_the_grid_within_a_frame() {
    let session = session("/bin/cat", &[]);
    sleep(Duration::from_millis(100));
    let keys: Vec<String> = (0..200).map(|i| format!("k{i:03}")).collect();
    let mut samples: Vec<Duration> = keys
        .iter()
        .map(|key| {
            let t = echo_time(&session, key);
            session.write(b"\r".to_vec());
            sleep(Duration::from_millis(2));
            let _ = session.frame();
            t
        })
        .collect();
    let (median, p99) = (percentile(&mut samples, 0.5), percentile(&mut samples, 0.99));
    println!("keystroke to grid: median {median:?}, p99 {p99:?} (budget 8 ms with drawing)");
    let factor: f64 = std::env::var("OYEZ_BUDGET_FACTOR").ok().and_then(|f| f.parse().ok()).unwrap_or(1.0);
    let limit = Duration::from_millis(8).mul_f64(factor);
    assert!(p99 < limit, "p99 {p99:?} is over {limit:?}");
}

/// 50 MB of 80-column lines, the shape of a big build's output. (`yes`, with a newline every two
/// bytes, mostly measures how slowly macOS's PTY handles newlines: 2 MB/s even for `script`.)
fn build_output_command(bytes: usize) -> String {
    format!("yes {} | head -c {bytes}", "x".repeat(79))
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn output_streams_at_the_speed_of_the_pty() {
    const BYTES: usize = 50_000_000;
    let command = build_output_command(BYTES);

    let session = session("/bin/sh", &["-c", &command]);
    let start = Instant::now();
    while session.exit_code().is_none() {
        // A renderer's pace: a frame every 8 ms.
        sleep(Duration::from_millis(8));
        let _ = session.frame();
        assert!(start.elapsed() < Duration::from_secs(60), "the output never finished");
    }
    let ours = BYTES as f64 / 1e6 / start.elapsed().as_secs_f64();

    // The ceiling: `script` reads the same stream from a PTY and does nothing else with it.
    let start = Instant::now();
    let status = std::process::Command::new("script")
        .args(["-q", "/dev/null", "/bin/sh", "-c", &command])
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let ceiling = BYTES as f64 / 1e6 / start.elapsed().as_secs_f64();

    println!("output: {ours:.0} MB/s, macOS PTY ceiling {ceiling:.0} MB/s ({:.0}%)", ours / ceiling * 100.0);
    assert!(ours >= ceiling * 0.8, "{ours:.0} MB/s is under 80% of the {ceiling:.0} MB/s ceiling");
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn typing_gets_through_a_flood_of_output() {
    // Output floods the screen in the background while `cat` writes every line it receives to a
    // file. A typed key scrolls off screen in microseconds under a flood, so delivery is checked
    // where it lands: every key, in order, and how long each took.
    let received = std::env::temp_dir().join(format!("oyez-budget-keys-{}", std::process::id()));
    let program = format!("stty -echo; {} & exec cat > '{}'", build_output_command(200_000_000), received.display());
    let session = session("/bin/sh", &["-c", &program]);
    sleep(Duration::from_millis(300));

    let keys: Vec<String> = (0..50).map(|i| format!("key{i:02}")).collect();
    let mut samples: Vec<Duration> = keys
        .iter()
        .map(|key| {
            let start = Instant::now();
            assert!(session.write(format!("{key}\n").into_bytes()));
            loop {
                let text = std::fs::read_to_string(&received).unwrap_or_default();
                if text.lines().any(|line| line == key) {
                    break start.elapsed();
                }
                assert!(start.elapsed() < Duration::from_secs(5), "`{key}` was never received");
                sleep(Duration::from_micros(200));
            }
        })
        .collect();
    let text = std::fs::read_to_string(&received).unwrap();
    let _ = std::fs::remove_file(&received);
    assert_eq!(text.lines().collect::<Vec<_>>(), keys, "every key, once, in order");
    let (median, p99) = (percentile(&mut samples, 0.5), percentile(&mut samples, 0.99));
    println!("a typed line reaches the program during a flood: median {median:?}, p99 {p99:?}; none dropped");
}

/// `bytes` of 80-column lines, each different, as a build prints them (`yes` repeats one line,
/// which a look would never copy).
fn distinct_lines(bytes: usize) -> PathBuf {
    let path = std::env::temp_dir().join(format!("oyez-budget-lines-{}-{bytes}", std::process::id()));
    let mut text = String::with_capacity(bytes + 80);
    let mut line = 0u64;
    while text.len() < bytes {
        text.push_str(&format!("{line:>8} compiling crate-{:<60}\n", line * 2_654_435_761 % 1_000_003));
        line += 1;
    }
    std::fs::write(&path, text).unwrap();
    path
}

/// The CPU time this process has used: the sessions' reader threads and the frames taken here.
fn cpu_time() -> Duration {
    // SAFETY: getrusage writes one `rusage` into the zeroed value it is given.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage
    };
    let time = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    time(usage.ru_utime) + time(usage.ru_stime)
}

/// Six panes each `cat` a file at once while a renderer takes a frame of each every 8 ms: how
/// long until all are done, and how long each frame took.
fn six_floods(file: &std::path::Path, glances: bool) -> (Duration, Vec<Duration>) {
    let command = format!("cat '{}'", file.display());
    let size = GridSize { columns: 120, lines: 40 };
    let sessions: Vec<Session> = (0..6).map(|_| session_with("/bin/sh", &["-c", &command], size, glances)).collect();
    let start = Instant::now();
    let mut frames = Vec::new();
    while sessions.iter().any(|session| session.exit_code().is_none()) {
        sleep(Duration::from_millis(8));
        for session in &sessions {
            let frame = Instant::now();
            let _ = session.frame();
            frames.push(frame.elapsed());
        }
        assert!(start.elapsed() < Duration::from_secs(120), "the floods never finished");
    }
    (start.elapsed(), frames)
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn looking_at_the_screen_through_six_floods() {
    let file = distinct_lines(20_000_000);
    let (mut on, mut off, mut frames_on, mut frames_off) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The run after another pays for its panes closing: a run to warm up, thrown away, then each
    // way first as often as the other.
    six_floods(&file, true);
    for pair in 0..6 {
        for glances in [pair % 2 == 1, pair % 2 == 0] {
            let (time, frames) = six_floods(&file, glances);
            let (times, all) = if glances { (&mut on, &mut frames_on) } else { (&mut off, &mut frames_off) };
            times.push(time);
            all.extend(frames);
        }
    }
    let _ = std::fs::remove_file(&file);
    let (on, off) = (percentile(&mut on, 0.5), percentile(&mut off, 0.5));
    let cost = on.as_secs_f64() / off.as_secs_f64() - 1.0;
    let (p99_on, p99_off) = (percentile(&mut frames_on, 0.99), percentile(&mut frames_off, 0.99));
    let (max_on, max_off) = (*frames_on.last().unwrap(), *frames_off.last().unwrap());
    println!(
        "six floods of 20 MB, median of 6: {off:?} without looking, {on:?} looking ({:+.1}%); frames p99 {p99_off:?} without, {p99_on:?} looking; slowest {max_off:?} without, {max_on:?} looking",
        cost * 100.0
    );
    // On a Mac doing anything else this swings by several percent either way: it is a report, and
    // fails only on a gross regression. The bound is `one_look_at_a_full_screen` and the reader's
    // look every 100 ms at most (`tests/session.rs`): at most 0.5 ms of a pane's reader a second.
    assert!(cost < 0.10, "looking costs {:.1}%", cost * 100.0);
    let worse = p99_on.saturating_sub(p99_off);
    assert!(worse < Duration::from_millis(5), "looking made the 99th percentile frame {worse:?} slower");
}

/// A full-screen program redrawing every row of a 120 x 40 screen, `frames` times, a millisecond
/// apart: the most a look can cost, a small batch each, every row new.
fn agent_redraws(frames: usize, glances: bool) -> Duration {
    let script = format!(
        r#"$|=1; print "\e[?1049h"; for my $f (1..{frames}) {{ print "\e[H"; for my $r (1..40) {{ printf "%-119s\r\n", "frame $f row $r " . ("x" x ($r % 50)) }} select(undef,undef,undef,0.001) }}"#
    );
    let session = session_with("/usr/bin/perl", &["-e", &script], GridSize { columns: 120, lines: 40 }, glances);
    let (start, cpu) = (Instant::now(), cpu_time());
    while session.exit_code().is_none() {
        sleep(Duration::from_millis(8));
        let _ = session.frame();
        assert!(start.elapsed() < Duration::from_secs(60), "the redraws never finished");
    }
    cpu_time() - cpu
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn looking_at_an_agent_redrawing_costs_little_cpu() {
    const FRAMES: usize = 3000;
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        off.push(agent_redraws(FRAMES, false));
        on.push(agent_redraws(FRAMES, true));
    }
    let (on, off) = (*on.iter().min().unwrap(), *off.iter().min().unwrap());
    let per_frame = (on.saturating_sub(off)) / FRAMES as u32;
    println!(
        "{FRAMES} full redraws: {off:?} CPU without looking, {on:?} looking: {per_frame:?} a redraw, {:.2}% of a core at 60 redraws a second",
        per_frame.as_secs_f64() * 60.0 * 100.0
    );
}

#[test]
#[ignore = "a benchmark: run with --release, see the module docs"]
fn one_look_at_a_full_screen() {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    use oyez_terminal::screen::{Glance, new_term};

    let mut term = new_term(200, 50, 0, VoidListener);
    let text: String = (0..50).map(|row| format!("{row:>4} {}\r\n", "abcdefghij".repeat(19))).collect();
    Processor::<StdSyncHandler>::new().advance(&mut term, text.trim_end().as_bytes());
    let mut glance = Glance::default();
    const LOOKS: u32 = 2000;
    let start = Instant::now();
    for _ in 0..LOOKS {
        glance.look(&term, |_| false);
    }
    let new = start.elapsed() / LOOKS;
    let known: std::collections::HashSet<u64> = glance.rows.iter().copied().collect();
    let start = Instant::now();
    for _ in 0..LOOKS {
        glance.look(&term, |hash| known.contains(&hash));
    }
    let same = start.elapsed() / LOOKS;
    println!("one look at 200 x 50: {new:?} every row new, {same:?} every row known");
    // Ten looks a second at most, each holding the emulator this long: under 1 ms a second.
    let factor: f64 = std::env::var("OYEZ_BUDGET_FACTOR").ok().and_then(|f| f.parse().ok()).unwrap_or(1.0);
    let limit = Duration::from_micros(100).mul_f64(factor);
    assert!(new.max(same) < limit, "a look takes {:?}, over {limit:?}", new.max(same));
}
