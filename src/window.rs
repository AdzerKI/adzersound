use crate::Result;
use crate::engine::Shared;
use crate::settings::{self, NAME};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
    PostQuitMessage, RegisterClassW, SetWindowLongPtrW, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY,
    WM_ENDSESSION, WNDCLASSW, WS_OVERLAPPED,
};
use windows_core::{HSTRING, PCWSTR};

pub fn open(shared: &Shared) -> Result<()> {
    let name = HSTRING::from(NAME);
    let class = WNDCLASSW {
        lpfnWndProc: Some(answer),
        lpszClassName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            &name,
            &name,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        SetWindowLongPtrW(window, GWLP_USERDATA, &raw const *shared as isize);
    }
    Ok(())
}

unsafe extern "system" fn answer(
    window: HWND,
    message: u32,
    word: WPARAM,
    long: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_CLOSE => {
                leave(window);
                let _ = DestroyWindow(window);
            }
            WM_ENDSESSION if word.0 != 0 => leave(window),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(window, message, word, long),
        }
    }
    LRESULT(0)
}

unsafe fn leave(window: HWND) {
    let shared = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Shared).as_ref() };
    if let Some(shared) = shared {
        if shared.engaged() {
            let _ = settings::set_left();
        }
        shared.leave();
    }
}
