//! Explorer puts its taskbars back in sight again and again when a strip is reserved at an edge of the screen. Its part is played by
//! a copy of this file that is called `explorer.exe`, and does what was written down on a computer with two screens. None of them may
//! be left in sight, and all has to be as it was once they are given back.
//!
//! This wants a desktop without an Explorer, where nobody works, and has to be told that it is on one.
use smooth_platform::{taskbar, wins};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ROUND: u32 = WM_APP + 1;
const MS: fn(u64) -> Duration = Duration::from_millis;

enum Does {
    Show(usize),
    /// For so many milliseconds it does what others want from it. All the rest of the time it is busy, and that has to wait.
    Answer(u64),
}
use Does::*;
/// What it did, and when. The second one is also back 2 ms after it was hidden, three times.
const RECORDED: [(u64, Does); 9] = [(0, Show(0)), (58, Show(0)), (64, Show(1)), (161, Show(0)), (219, Show(0)), (223, Answer(14)), (305, Show(0)), (317, Show(0)), (327, Answer(14))];

static BARS: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];
static LEFT: AtomicI32 = AtomicI32::new(0);
/// How much later than it wanted to the program comes to its timer. Its interface has other things to do as well.
static LATE: AtomicU64 = AtomicU64::new(0);

unsafe extern "system" fn explorer(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hidden = || unsafe { &*(l.0 as *const WINDOWPOS) }.flags.contains(SWP_HIDEWINDOW);
    match m {
        ROUND => {
            LEFT.store(3, SeqCst);
            let begin = Instant::now();
            for (at, what) in RECORDED {
                sleep((begin + MS(at)).saturating_duration_since(Instant::now()));
                match what {
                    Show(n) => unsafe {
                        let _ = SetWindowPos(HWND(BARS[n].load(SeqCst) as _), None, 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    },
                    Answer(ms) => {
                        let (until, mut m) = (Instant::now() + MS(ms), MSG::default());
                        while Instant::now() < until {
                            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                                unsafe { DispatchMessageW(&m) };
                            }
                            sleep(MS(1));
                        }
                    }
                }
            }
        }
        WM_WINDOWPOSCHANGED if hidden() && h.0 as isize == BARS[1].load(SeqCst) && LEFT.fetch_sub(1, SeqCst) > 0 => {
            spawn(|| {
                sleep(MS(2));
                let _ = unsafe { ShowWindowAsync(HWND(BARS[1].load(SeqCst) as _), SW_SHOWNA) };
            });
        }
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
#[test]
#[ignore = "is started by the other one"]
fn explorer_itself() {
    if std::env::var_os("SMOOTH_LAB_EXPLORER").is_none() {
        return;
    }
    unsafe {
        for (n, class) in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")].into_iter().enumerate() {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(explorer), lpszClassName: class, ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, class, None, WS_POPUP, 0, 300 * n as i32, 800, 48, None, None, None, None).unwrap();
            BARS[n].store(h.0 as isize, SeqCst);
            let _ = ShowWindow(h, SW_SHOWNA);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
}
#[test]
#[ignore = "is started by the other one"]
fn somebody_else_gives_it_back() {
    if std::env::var_os("SMOOTH_LAB_RESTORE").is_some() {
        taskbar::restore();
    }
}

struct Explorer(Child, PathBuf);
impl Explorer {
    fn start(dir: &std::path::Path) -> Explorer {
        let exe = dir.join("explorer.exe");
        if !exe.exists() {
            std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        }
        let child = Command::new(&exe).args(["--exact", "explorer_itself", "--ignored"]).env("SMOOTH_LAB_EXPLORER", "1").spawn().unwrap();
        let e = Explorer(child, dir.into());
        assert!(soon(|| taskbar::explorer_bars().len() == 2), "it does not start");
        e
    }
}
impl Drop for Explorer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn soon(what: impl Fn() -> bool) -> bool {
    (0..300).any(|_| {
        sleep(MS(10));
        what()
    })
}
fn seen() -> usize {
    taskbar::explorer_bars().into_iter().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool()).count()
}
fn styles() -> Vec<isize> {
    taskbar::explorer_bars().into_iter().map(|h| unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) }).collect()
}
/// How many of them let everything through.
fn clear() -> usize {
    let alpha = |h: HWND| {
        let (mut a, mut how) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
        unsafe { GetLayeredWindowAttributes(h, None, Some(&mut a), Some(&mut how)) }.map_or(255, |()| a)
    };
    taskbar::explorer_bars().into_iter().filter(|h| alpha(*h) == 0).count()
}

#[test]
#[ignore = "wants a desktop without an Explorer"]
fn it_stays_away_and_comes_back() {
    if std::env::var_os("SMOOTH_LAB").is_none() {
        return;
    }
    assert!(taskbar::explorer_bars().is_empty(), "this is somebody's desktop");
    let dir = std::env::temp_dir().join(format!("sixmonthpeek-taskbar-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Nobody else runs in this process yet.
    unsafe { std::env::set_var("SMOOTH_HOME", &dir) };
    let note = dir.join("taskbar.txt");
    let first = Explorer::start(&dir);
    let was = styles();

    // What the program does when it hears of one.
    let (tx, rx) = channel();
    wins::watch(std::sync::Arc::new(move |c| drop(tx.send(c))));
    spawn(move || {
        let mut due: Option<Instant> = None;
        loop {
            match rx.recv_timeout(due.map_or(MS(60_000), |d| (d + MS(LATE.load(SeqCst))).saturating_duration_since(Instant::now()))) {
                Ok(wins::Change::Taskbar) => {
                    taskbar::cover();
                    let then = Instant::now() + MS(300);
                    due = Some(due.map_or(then, |d| d.min(then)));
                }
                Ok(_) => {}
                Err(_) if due.take().is_some() => taskbar::cover_again(),
                Err(_) => {}
            }
        }
    });
    taskbar::hide();
    assert!(soon(|| seen() == 0) && note.exists());

    let rounds = std::env::var("SMOOTH_LAB_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(24);
    let mut left = vec![];
    for n in 0..rounds {
        let bar = taskbar::explorer_bars()[0];
        LATE.store(n % 24, SeqCst);
        unsafe { PostMessageW(Some(bar), ROUND, WPARAM(0), LPARAM(0)).unwrap() };
        sleep(MS(1100));
        if seen() > 0 {
            left.push(n);
        }
    }
    println!("left in sight after {} of {rounds} rounds: {left:?}", left.len());
    assert!(left.is_empty());
    assert_eq!(clear(), 2, "nothing is seen of how it comes and goes");

    // Explorer ends, and a new one comes with new windows.
    drop(first);
    let _second = Explorer::start(&dir);
    assert!(soon(|| seen() == 0 && clear() == 2));

    taskbar::restore();
    assert!(soon(|| seen() == 2), "given back");
    assert_eq!((clear(), styles(), note.exists()), (0, was.clone(), false));
    sleep(MS(700));
    assert_eq!((seen(), clear()), (2, 0), "and it stays");

    // Again, and then it is given back by another process while this one still looks after it, as `--restore` does. In the last
    // round the note is lost.
    for n in 0..13 {
        taskbar::hide();
        assert!(soon(|| seen() == 0 && clear() == 2));
        if n == 12 {
            std::fs::remove_file(&note).unwrap();
        }
        let done = Command::new(std::env::current_exe().unwrap()).args(["--exact", "somebody_else_gives_it_back", "--ignored"]).env("SMOOTH_LAB_RESTORE", "1").output().unwrap();
        assert!(done.status.success());
        sleep(MS(400));
        assert_eq!((seen(), clear(), styles(), note.exists()), (2, 0, was.clone(), false));
    }
    let _ = std::fs::remove_dir_all(dir);
}
