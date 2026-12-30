#![windows_subsystem = "windows"]

use adzersound::discovery::Found;
use adzersound::engine::Shared;
use adzersound::{Result, capture, engine, prompt, settings, setup, tray};
use std::path::Path;
use std::sync::Arc;
use std::thread::spawn;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows_core::w;

fn main() -> Result<()> {
    windows_core::init_mta()?;
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["listen", seconds] => {
            let length = Duration::from_secs(seconds.parse()?);
            println!("{}", capture::listen(length)?);
            return Ok(());
        }
        ["install", package] => return setup::install(Path::new(package)),
        ["remove"] => return setup::remove(),
        _ => {}
    }
    if !first()? {
        return prompt::running(settings::text());
    }
    settings::begin()?;
    let (shared, found) = (Arc::new(Shared::default()), Found::default());
    let search = found.clone();
    spawn(move || search.run());
    let (playing, receivers) = (shared.clone(), found.clone());
    spawn(move || engine::run(&playing, &receivers));
    tray::run(&shared, &found)
}

fn first() -> Result<bool> {
    unsafe {
        CreateMutexW(None, false, w!("AdzerSound"))?;
        Ok(GetLastError() != ERROR_ALREADY_EXISTS)
    }
}
