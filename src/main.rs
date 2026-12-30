#![windows_subsystem = "windows"]

use adzersound::discovery::Found;
use adzersound::engine::Shared;
use adzersound::{Result, capture, engine, tray};
use std::sync::Arc;
use std::thread::spawn;
use std::time::Duration;

fn main() -> Result<()> {
    windows_core::init_mta()?;
    let words: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, seconds] = words.as_slice()
        && mode == "listen"
    {
        let length = Duration::from_secs(seconds.parse()?);
        println!("{}", capture::listen(length)?);
        return Ok(());
    }
    let (shared, found) = (Arc::new(Shared::default()), Found::default());
    let search = found.clone();
    spawn(move || search.run());
    let (playing, receivers) = (shared.clone(), found.clone());
    spawn(move || engine::run(&playing, &receivers));
    tray::run(&shared, &found)
}
