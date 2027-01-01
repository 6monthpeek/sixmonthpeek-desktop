//! What programs ask of the list of tasks, asked with the real `ITaskbarList4` of Windows. It needs a desktop of its own, where no
//! Explorer is: `cargo test -p smooth-platform --test badges -- --ignored` in a hidden one.
use smooth_platform::tray::{self, Event};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{ITaskbarList4, TaskbarList, TBPF_ERROR, TBPF_NOPROGRESS, THUMBBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The next badge of a window, or `None` if there is none in time.
fn badge(rx: &Receiver<Event>, of: HWND) -> Option<bool> {
    let end = Instant::now() + Duration::from_secs(3);
    while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if let Event::Badge { hwnd, image } = e {
            assert_eq!(hwnd, of.0 as isize);
            return Some(image.is_some_and(|p| p.w > 0 && p.bgra.iter().any(|b| *b != 0)));
        }
    }
    None
}

#[test]
#[ignore = "needs a desktop without Explorer"]
fn a_badge_arrives_and_nothing_else_goes_wrong() {
    unsafe {
        assert!(FindWindowW(w!("Shell_TrayWnd"), None).is_err(), "there is a taskbar on this desktop");
        let (tx, rx) = channel();
        tray::start(std::sync::Arc::new(move |e| {
            let _ = tx.send(e);
        }));
        let end = Instant::now() + Duration::from_secs(5);
        while FindWindowW(w!("Shell_TrayWnd"), None).is_err() {
            assert!(Instant::now() < end, "nobody hosts the icons");
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mine = CreateWindowExW(Default::default(), w!("STATIC"), w!("Chat"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 300, 200, None, None, None, None).unwrap();
        let list: ITaskbarList4 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).unwrap();
        list.HrInit().expect("the list of tasks is found");
        list.SetOverlayIcon(mine, LoadIconW(None, IDI_ERROR).unwrap(), w!("3 new messages")).unwrap();
        assert_eq!(badge(&rx, mine), Some(true));

        // All the rest a program may ask for. Some of it comes with a handle that only its receiver may open.
        let button = THUMBBUTTON { iId: 1, hIcon: LoadIconW(None, IDI_WARNING).unwrap(), ..Default::default() };
        let part = RECT { left: 0, top: 0, right: 50, bottom: 50 };
        let asked = [
            ("progress", list.SetProgressState(mine, TBPF_ERROR)),
            ("value", list.SetProgressValue(mine, 40, 100)),
            ("no progress", list.SetProgressState(mine, TBPF_NOPROGRESS)),
            ("buttons", list.ThumbBarAddButtons(mine, &[button])),
            ("new buttons", list.ThumbBarUpdateButtons(mine, &[button])),
            ("tip", list.SetThumbnailTooltip(mine, w!("A chat"))),
            ("clip", list.SetThumbnailClip(mine, &part)),
            ("full screen", list.MarkFullscreenWindow(mine, true)),
            ("no tab", list.DeleteTab(mine)),
            ("tab", list.AddTab(mine)),
            ("front", list.ActivateTab(mine)),
        ];
        println!("{asked:?}");
        // Whoever hosts all this is still there and answers.
        let host = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
        let mut answer = 0;
        assert_ne!(SendMessageTimeoutW(host, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, Some(&mut answer)).0, 0);
        list.SetOverlayIcon(mine, HICON::default(), None).unwrap();
        assert_eq!(badge(&rx, mine), Some(false), "it is taken away again");
    }
}
