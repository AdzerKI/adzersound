use crate::{Result, endpoint, route, settings};
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_registry::LOCAL_MACHINE;

const DRIVER: &str = "VBCABLE_Setup_x64.exe";
const ENTRY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VB:VBCABLE {87459874-1236-4469}";
const REMOVER: &str = "UninstallString";
const LIMIT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(500);
const CALM: Duration = Duration::from_secs(4);

pub fn install(package: &Path) -> Result<()> {
    if !endpoint::installed()? {
        let output = endpoint::current();
        drive(&package.join(DRIVER), "-i", true)?;
        settings::set_own_cable()?;
        if let Ok(output) = output {
            endpoint::select(&output)?;
        }
    }
    endpoint::arrange(false)
}

pub fn remove() -> Result<()> {
    route::to_computer()?;
    if settings::own_cable() {
        let remover = LOCAL_MACHINE.open(ENTRY)?.get_string(REMOVER)?;
        drive(Path::new(&remover), "-u", false)?;
    } else if endpoint::installed()? {
        endpoint::arrange(true)?;
        endpoint::label(endpoint::MAKER_LABEL)?;
    }
    settings::forget()
}

fn drive(program: &Path, mode: &str, wanted: bool) -> Result<()> {
    let status = Command::new(program).args([mode, "-h"]).status()?;
    let limit = Instant::now() + LIMIT;
    let (mut known, mut since) = (0, Instant::now());
    while (known > 0) != wanted || since.elapsed() < CALM {
        if Instant::now() > limit {
            return Err(format!("VB-CABLE setup {mode} changed nothing, {status}").into());
        }
        sleep(PAUSE);
        let count = endpoint::count()?;
        if count != known {
            (known, since) = (count, Instant::now());
        }
    }
    Ok(())
}
