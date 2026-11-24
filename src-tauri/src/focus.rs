use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use serde::Serialize;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CallNextHookEx, DispatchMessageW, HC_ACTION, SetWindowsHookExW,
    UnhookWindowsHookEx, WH_MOUSE_LL, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL,
    EVENT_OBJECT_NAMECHANGE, EVENT_SYSTEM_FOREGROUND,
    EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetForegroundWindow, GetMessageW,
    GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, MSG, OBJID_WINDOW, PostThreadMessageW, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_QUIT, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use crate::engine::EngineMsg;
use crate::settings::HistoryModifier;

/// Modifier of the history shortcut. Read by the mouse hook on every middle
/// click, written by the engine when the settings change.
static HISTORY_MODIFIER: AtomicU8 = AtomicU8::new(HistoryModifier::Ctrl as u8);

pub fn set_history_modifier(modifier: HistoryModifier) {
    HISTORY_MODIFIER.store(modifier as u8, Ordering::Relaxed);
}

/// A top level window as shown in the source picker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WindowInfo {
    pub pid: u32,
    pub exe: String,
    pub title: String,
}

/// Watches which window is in the foreground, and the modifier + middle click
/// shortcut that opens the subtitle history.
///
/// Event driven through `SetWinEventHook`, so it costs nothing while the user
/// does not switch windows; there is no polling timer. Title changes of the
/// foreground window are tracked too, because switching browser tabs only
/// changes the title, not the window.
///
/// The shortcut needs a low level mouse hook because the subtitles never take
/// focus. The hook only checks one message type and returns immediately, and
/// it exists only while translation is enabled.
pub struct FocusWatcher {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

thread_local! {
    static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
    static SHORTCUT: RefCell<Option<Shortcut>> = const { RefCell::new(None) };
}

struct Shortcut {
    events: Sender<EngineMsg>,
    /// The button release that belongs to a consumed press is consumed too,
    /// so the application below never sees half of a click.
    swallow_release: bool,
    /// After the shortcut, wheel turns are consumed until the modifier key is
    /// released. Pressing the wheel button usually turns the wheel a notch,
    /// and Ctrl + wheel would zoom the browser below.
    swallow_wheel: bool,
}

struct HookState {
    events: Sender<EngineMsg>,
    title_hook: Option<HWINEVENTHOOK>,
    title_hook_pid: u32,
    last: Option<WindowInfo>,
}

impl FocusWatcher {
    pub fn start(events: Sender<EngineMsg>) -> Option<Self> {
        let (id_tx, id_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("focus-watcher".into())
            .spawn(move || run(events, id_tx))
            .ok()?;
        let thread_id = id_rx.recv().ok()?;
        Some(Self {
            thread_id,
            thread: Some(thread),
        })
    }
}

impl Drop for FocusWatcher {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(events: Sender<EngineMsg>, id_tx: Sender<u32>) {
    unsafe {
        let foreground_hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        SHORTCUT.with(|s| {
            *s.borrow_mut() = Some(Shortcut {
                events: events.clone(),
                swallow_release: false,
                swallow_wheel: false,
            })
        });
        let module = GetModuleHandleW(None).ok().map(Into::into);
        let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0).ok();
        HOOK_STATE.with(|s| {
            *s.borrow_mut() = Some(HookState {
                events,
                title_hook: None,
                title_hook_pid: 0,
                last: None,
            })
        });
        let _ = id_tx.send(GetCurrentThreadId());

        // Report the window that is already focused when the app starts.
        report_foreground();

        // Hooks registered with WINEVENT_OUTOFCONTEXT are delivered through
        // this thread's message queue, so it must pump messages.
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }

        HOOK_STATE.with(|s| {
            if let Some(state) = s.borrow_mut().take()
                && let Some(hook) = state.title_hook
            {
                let _ = UnhookWinEvent(hook);
            }
        });
        let _ = UnhookWinEvent(foreground_hook);
        if let Some(hook) = mouse_hook {
            let _ = UnhookWindowsHookEx(hook);
        }
        SHORTCUT.with(|s| s.borrow_mut().take());
    }
}

/// Modifier + middle click toggles the history view. The click is consumed so
/// the browser does not also start auto scrolling or open a link in a new tab.
unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let message = wparam.0 as u32;
        let consumed = SHORTCUT.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(shortcut) = borrow.as_mut() else {
                return false;
            };
            match message {
                WM_MBUTTONDOWN if modifier_pressed() => {
                    let _ = shortcut.events.send(EngineMsg::ToggleHistory);
                    shortcut.swallow_release = true;
                    shortcut.swallow_wheel = true;
                    true
                }
                WM_MBUTTONUP if shortcut.swallow_release => {
                    shortcut.swallow_release = false;
                    true
                }
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL if shortcut.swallow_wheel => {
                    shortcut.swallow_wheel = modifier_pressed();
                    shortcut.swallow_wheel
                }
                _ => false,
            }
        });
        if consumed {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// True while exactly the configured modifier keys are held down.
fn modifier_pressed() -> bool {
    // The high bit is set while the key is held down.
    let down = |key: u16| unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 };
    let (ctrl, shift) = (down(VK_CONTROL.0), down(VK_SHIFT.0));
    match HISTORY_MODIFIER.load(Ordering::Relaxed) {
        m if m == HistoryModifier::Shift as u8 => shift && !ctrl,
        m if m == HistoryModifier::CtrlShift as u8 => ctrl && shift,
        _ => ctrl && !shift,
    }
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_OBJECT_NAMECHANGE {
        let is_foreground_title = id_object == OBJID_WINDOW.0
            && id_child == CHILDID_SELF as i32
            && hwnd == unsafe { GetForegroundWindow() };
        if !is_foreground_title {
            return;
        }
    }
    report_foreground();
}

fn report_foreground() {
    let hwnd = unsafe { GetForegroundWindow() };
    let Some(info) = describe_window(hwnd) else {
        return;
    };
    // Our own overlay and settings windows never change the captured source.
    if info.pid == std::process::id() {
        return;
    }
    HOOK_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return;
        };
        watch_titles_of(state, hwnd);
        if state.last.as_ref() != Some(&info) {
            state.last = Some(info.clone());
            let _ = state.events.send(EngineMsg::Focus(info));
        }
    });
}

/// Title change events are only subscribed for the foreground process.
/// Listening system wide would wake this thread for every label change in
/// every application.
fn watch_titles_of(state: &mut HookState, hwnd: HWND) {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || pid == state.title_hook_pid {
        return;
    }
    unsafe {
        if let Some(old) = state.title_hook.take() {
            let _ = UnhookWinEvent(old);
        }
        let hook = SetWinEventHook(
            EVENT_OBJECT_NAMECHANGE,
            EVENT_OBJECT_NAMECHANGE,
            None,
            Some(on_event),
            pid,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        state.title_hook = (!hook.is_invalid()).then_some(hook);
    }
    state.title_hook_pid = pid;
}

fn describe_window(hwnd: HWND) -> Option<WindowInfo> {
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let mut exe = process_name(pid)?;

    // Store apps are hosted inside ApplicationFrameHost.exe; the process that
    // actually plays audio owns one of its child windows.
    if exe.eq_ignore_ascii_case("ApplicationFrameHost.exe")
        && let Some(child_pid) = hosted_app_pid(hwnd, pid)
        && let Some(child_exe) = process_name(child_pid)
    {
        pid = child_pid;
        exe = child_exe;
    }
    Some(WindowInfo {
        pid,
        exe,
        title: window_title(hwnd),
    })
}

fn window_title(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

/// Returns the executable file name (for example `chrome.exe`) of a process.
pub fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_owned)
    }
}

fn hosted_app_pid(frame: HWND, frame_pid: u32) -> Option<u32> {
    struct Search {
        frame_pid: u32,
        found: u32,
    }
    unsafe extern "system" fn visit(child: HWND, param: LPARAM) -> BOOL {
        let search = unsafe { &mut *(param.0 as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(child, Some(&mut pid)) };
        if pid != 0 && pid != search.frame_pid {
            search.found = pid;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut search = Search {
        frame_pid,
        found: 0,
    };
    unsafe {
        let _ = EnumChildWindows(
            Some(frame),
            Some(visit),
            LPARAM(&mut search as *mut Search as isize),
        );
    }
    (search.found != 0).then_some(search.found)
}

/// Lists the visible, user facing top level windows (what Alt+Tab shows).
pub fn list_windows() -> Vec<WindowInfo> {
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        let list = unsafe { &mut *(param.0 as *mut Vec<HWND>) };
        unsafe {
            let tool_window = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
            let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
            if IsWindowVisible(hwnd).as_bool() && !tool_window && !owned {
                list.push(hwnd);
            }
        }
        BOOL(1)
    }

    let mut handles: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut handles as *mut Vec<HWND> as isize));
    }
    let own_pid = std::process::id();
    let mut windows: Vec<WindowInfo> = handles
        .into_iter()
        .filter_map(describe_window)
        .filter(|w| w.pid != own_pid && !w.title.trim().is_empty())
        .filter(|w| !is_shell_window(&w.exe))
        .collect();
    windows.sort_by_key(|w| w.exe.to_lowercase());
    windows.dedup();
    windows
}

fn is_shell_window(exe: &str) -> bool {
    const SHELL: [&str; 4] = [
        "explorer.exe",
        "TextInputHost.exe",
        "SystemSettings.exe",
        "ShellExperienceHost.exe",
    ];
    SHELL.iter().any(|s| s.eq_ignore_ascii_case(exe))
}
