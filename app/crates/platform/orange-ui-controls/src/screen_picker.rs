//! One-shot system screen sampling with a portable viewport fallback.

use std::sync::{Arc, Mutex, mpsc};

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
const PICK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug)]
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    allow(dead_code)
)]
pub(crate) enum Outcome {
    Sample([u8; 4]),
    Cancelled,
    Unavailable,
}

#[derive(Clone, Debug)]
pub(crate) struct Session {
    receiver: Arc<Mutex<mpsc::Receiver<Outcome>>>,
    deadline: std::time::Instant,
}

impl Session {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn new(receiver: Arc<Mutex<mpsc::Receiver<Outcome>>>) -> Self {
        Self {
            receiver,
            deadline: std::time::Instant::now() + PICK_TIMEOUT,
        }
    }

    pub(crate) fn try_recv(&self) -> Result<Outcome, mpsc::TryRecvError> {
        let result = self
            .receiver
            .lock()
            .map_err(|_| mpsc::TryRecvError::Disconnected)?
            .try_recv();
        if matches!(result, Err(mpsc::TryRecvError::Empty))
            && std::time::Instant::now() >= self.deadline
        {
            return Ok(Outcome::Cancelled);
        }
        result
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) fn start() -> Option<Session> {
    None
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "RGB channels are rounded and bounded to 0 through 255"
)]
fn rgb(red: f64, green: f64, blue: f64) -> Outcome {
    let channels = [red, green, blue];
    if !channels.into_iter().all(f64::is_finite) {
        return Outcome::Unavailable;
    }
    let [red, green, blue] =
        channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    Outcome::Sample([red, green, blue, 255])
}

#[cfg(target_os = "linux")]
pub(crate) fn start() -> Option<Session> {
    use ashpd::desktop::{Color, ResponseError};
    use std::sync::atomic::{AtomicBool, Ordering};

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (sender, receiver) = mpsc::channel();
    if std::thread::Builder::new()
        .name("orange-screen-picker".into())
        .spawn(move || {
            let result =
                futures_lite::future::block_on(async { Color::pick().send().await?.response() });
            let outcome = match result {
                Ok(color) => rgb(color.red(), color.green(), color.blue()),
                Err(ashpd::Error::Response(ResponseError::Cancelled)) => Outcome::Cancelled,
                Err(_) => Outcome::Unavailable,
            };
            ACTIVE.store(false, Ordering::Release);
            let _ = sender.send(outcome);
        })
        .is_err()
    {
        ACTIVE.store(false, Ordering::Release);
        return None;
    }
    Some(Session::new(Arc::new(Mutex::new(receiver))))
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(crate) fn start() -> Option<Session> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSColor, NSColorSampler, NSColorSpace};
    use std::sync::atomic::{AtomicBool, Ordering};

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    let _main_thread = MainThreadMarker::new()?;
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return None;
    }
    let (sender, receiver) = mpsc::channel();
    let handler = block2::RcBlock::new(move |color: *mut NSColor| {
        // SAFETY: AppKit supplies a live color for the callback or nil on cancellation.
        let color = unsafe { color.as_ref() };
        let outcome = color.map_or(Outcome::Cancelled, |color| {
            color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .map_or(Outcome::Unavailable, |srgb| {
                    rgb(
                        srgb.redComponent(),
                        srgb.greenComponent(),
                        srgb.blueComponent(),
                    )
                })
        });
        ACTIVE.store(false, Ordering::Release);
        let _ = sender.send(outcome);
    });
    // SAFETY: Called on AppKit's main thread. The sampler retains the callback
    // until selection completes, and the block captures only an owned sender.
    unsafe { NSColorSampler::new().showSamplerWithSelectionHandler(&handler) };
    Some(Session::new(Arc::new(Mutex::new(receiver))))
}

#[cfg(windows)]
pub(crate) use windows::start;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows {
    use super::{Outcome, PICK_TIMEOUT, Session};
    use std::{
        cell::Cell,
        ptr::{null, null_mut},
        sync::{
            Arc, Mutex, Weak,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Instant,
    };
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, POINT, WAIT_FAILED, WPARAM},
        Graphics::Gdi::{GetDC, GetPixel, ReleaseDC},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE},
            WindowsAndMessaging::{
                CallNextHookEx, HC_ACTION, MSLLHOOKSTRUCT, MWMO_INPUTAVAILABLE,
                MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
                SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_RBUTTONDOWN, WM_RBUTTONUP,
            },
        },
    };

    static ACTIVE: AtomicBool = AtomicBool::new(false);

    #[derive(Clone, Copy)]
    enum Choice {
        Waiting,
        Pressed(u32),
        Sample(POINT),
        Cancel,
    }

    thread_local! {
        static CHOICE: Cell<Choice> = const { Cell::new(Choice::Waiting) };
    }

    pub(crate) fn start() -> Option<Session> {
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return None;
        }
        let (sender, receiver) = mpsc::channel();
        let receiver = Arc::new(Mutex::new(receiver));
        let lifetime = Arc::downgrade(&receiver);
        if thread::Builder::new()
            .name("orange-screen-picker".into())
            .spawn(move || {
                let result = pick(lifetime);
                ACTIVE.store(false, Ordering::Release);
                let _ = sender.send(result);
            })
            .is_err()
        {
            ACTIVE.store(false, Ordering::Release);
            return None;
        }
        Some(Session::new(receiver))
    }

    unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            let handled = CHOICE.with(|state| match (state.get(), message as u32) {
                (Choice::Waiting, button @ (WM_LBUTTONDOWN | WM_RBUTTONDOWN)) => {
                    state.set(Choice::Pressed(button));
                    true
                }
                (Choice::Pressed(WM_LBUTTONDOWN), WM_LBUTTONUP) => {
                    // SAFETY: WH_MOUSE_LL with HC_ACTION supplies a valid MSLLHOOKSTRUCT
                    // for this call. Copy only the click point, leaving no borrowed data.
                    state.set(Choice::Sample(unsafe {
                        (*(data as *const MSLLHOOKSTRUCT)).pt
                    }));
                    true
                }
                (Choice::Pressed(WM_RBUTTONDOWN), WM_RBUTTONUP) => {
                    state.set(Choice::Cancel);
                    true
                }
                _ => false,
            });
            if handled {
                return 1;
            }
        }
        // SAFETY: Forward the original hook parameters. Windows ignores the handle argument.
        unsafe { CallNextHookEx(null_mut(), code, message, data) }
    }

    fn pick(lifetime: Weak<Mutex<mpsc::Receiver<Outcome>>>) -> Outcome {
        // SAFETY: This worker lives only for the pick. Keep its desktop DC in
        // physical coordinates to match the hook across differently scaled monitors.
        let dpi =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if dpi.is_null() {
            return Outcome::Unavailable;
        }
        // SAFETY: A null module name requests this process's executable handle.
        let module = unsafe { GetModuleHandleW(null_mut()) };
        // SAFETY: The low-level hook invokes our system-ABI callback on this thread.
        // The worker pumps messages and always removes the hook before returning.
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0) };
        if hook.is_null() {
            return Outcome::Unavailable;
        }
        let deadline = Instant::now() + PICK_TIMEOUT;
        let point = loop {
            // SAFETY: Checks the current pressed state of a single virtual key.
            let escape = unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) } < 0;
            if escape || Instant::now() >= deadline || lifetime.strong_count() == 0 {
                break Err(Outcome::Cancelled);
            }
            let mut message = Default::default();
            // SAFETY: `message` is a valid output buffer. PeekMessage delivers pending
            // low-level hook callbacks to this thread, even without an owned window.
            unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) };
            match CHOICE.get() {
                Choice::Sample(point) => break Ok(point),
                Choice::Cancel => break Err(Outcome::Cancelled),
                Choice::Waiting | Choice::Pressed(_) => {}
            }
            // SAFETY: No handle array is needed with a count of zero. Sleep
            // until input arrives, with a bounded wait for Escape and owner loss.
            let result = unsafe {
                MsgWaitForMultipleObjectsEx(0, null(), 40, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
            };
            if result == WAIT_FAILED {
                break Err(Outcome::Unavailable);
            }
        };
        // SAFETY: This is the live hook handle obtained by this worker above.
        unsafe { UnhookWindowsHookEx(hook) };
        match point {
            Ok(point) => sample(point).map_or(Outcome::Unavailable, Outcome::Sample),
            Err(outcome) => outcome,
        }
    }

    fn sample(point: POINT) -> Option<[u8; 4]> {
        // SAFETY: A null window requests the desktop DC. Use it on this thread only
        // and release it before returning. The hook supplies desktop pixel coordinates.
        let color = unsafe {
            let dc = GetDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let color = GetPixel(dc, point.x, point.y);
            ReleaseDC(null_mut(), dc);
            color
        };
        (color != u32::MAX).then(|| {
            let [r, g, b, _] = color.to_le_bytes();
            [r, g, b, 255]
        })
    }
}
