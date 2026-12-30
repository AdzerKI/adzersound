use crate::Result;
use crate::settings::NAME;
use crate::text::Text;
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{
    EM_SETLIMITTEXT, TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDF_ALLOW_DIALOG_CANCELLATION,
    TaskDialogIndirect,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DialogBoxParamW, EndDialog, GWLP_USERDATA, GetDlgItemTextW, GetWindowLongPtrW, IDCANCEL, IDOK,
    MESSAGEBOX_RESULT, SendDlgItemMessageW, SetDlgItemTextW, SetWindowLongPtrW, SetWindowTextW,
    WM_COMMAND, WM_INITDIALOG,
};
use windows_core::{HSTRING, PCWSTR, w};

const FIELD: i32 = 100;
const LIMIT: usize = 64;
static OPEN: Mutex<()> = Mutex::new(());

struct Form {
    text: &'static Text,
    typed: String,
}

pub fn leave(text: &Text) -> Result<bool> {
    let answers = [(IDOK, text.exit), (IDCANCEL, text.cancel)];
    Ok(ask(text.leave, text.left, &answers)? == IDOK)
}

pub fn running(text: &Text) -> Result<()> {
    ask(text.running, text.place, &[(IDOK, "OK")])?;
    Ok(())
}

fn ask(
    question: &str,
    detail: &str,
    answers: &[(MESSAGEBOX_RESULT, &str)],
) -> Result<MESSAGEBOX_RESULT> {
    let [name, question, detail] = [NAME, question, detail].map(HSTRING::from);
    let labels: Vec<_> = answers
        .iter()
        .map(|(_, label)| HSTRING::from(*label))
        .collect();
    let buttons: Vec<_> = answers
        .iter()
        .zip(&labels)
        .map(|((answer, _), label)| TASKDIALOG_BUTTON {
            nButtonID: answer.0,
            pszButtonText: PCWSTR(label.as_ptr()),
        })
        .collect();
    let dialog = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(name.as_ptr()),
        pszMainInstruction: PCWSTR(question.as_ptr()),
        pszContent: PCWSTR(detail.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&dialog, Some(&mut pressed), None, None)? };
    Ok(MESSAGEBOX_RESULT(pressed))
}

pub fn title(text: &'static Text, current: String) -> Option<String> {
    let _open = OPEN.try_lock().ok()?;
    let mut form = Form {
        text,
        typed: current,
    };
    let state = LPARAM(&raw mut form as isize);
    let closed = unsafe { DialogBoxParamW(None, w!("PROMPT"), None, Some(answer), state) };
    let typed = form.typed.trim();
    (closed == IDOK.0 as isize && !typed.is_empty()).then(|| typed.to_owned())
}

unsafe extern "system" fn answer(window: HWND, message: u32, word: WPARAM, long: LPARAM) -> isize {
    let done = match message {
        WM_INITDIALOG => unsafe { fill(window, long) },
        WM_COMMAND => match MESSAGEBOX_RESULT((word.0 & 0xffff) as i32) {
            IDOK => unsafe { accept(window) },
            IDCANCEL => unsafe { EndDialog(window, IDCANCEL.0 as isize) },
            _ => return 0,
        },
        _ => return 0,
    };
    done.is_ok() as isize
}

unsafe fn fill(window: HWND, state: LPARAM) -> windows_core::Result<()> {
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, state.0);
        let form = &*(state.0 as *const Form);
        SetWindowTextW(window, &HSTRING::from(form.text.title))?;
        SendDlgItemMessageW(window, FIELD, EM_SETLIMITTEXT, WPARAM(LIMIT), LPARAM(0));
        SetDlgItemTextW(window, FIELD, &HSTRING::from(&form.typed))?;
        SetDlgItemTextW(window, IDOK.0, &HSTRING::from(form.text.save))?;
        SetDlgItemTextW(window, IDCANCEL.0, &HSTRING::from(form.text.cancel))
    }
}

unsafe fn accept(window: HWND) -> windows_core::Result<()> {
    unsafe {
        let form = &mut *(GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Form);
        let mut typed = [0; LIMIT + 1];
        let length = GetDlgItemTextW(window, FIELD, &mut typed) as usize;
        form.typed = String::from_utf16_lossy(&typed[..length]);
        EndDialog(window, IDOK.0 as isize)
    }
}
