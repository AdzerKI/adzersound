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

pub fn install(package: &Path) -> Result<()> {
    if !endpoint::installed()? {
        let output = endpoint::current();
        let program = package.join(DRIVER);
        drive(&program, "-i", || Ok(endpoint::cable().is_ok()))?;
        settings::set_own_cable()?;
        if let Ok(output) = output {
            endpoint::select(&output)?;
        }
    } else if settings::fresh() {
        settings::set_former_cable(&endpoint::name()?, &endpoint::hidden()?)?;
    }
    endpoint::hide(&endpoint::spare()?)
}

pub fn remove() -> Result<()> {
    route::to_computer()?;
    if settings::own_cable() {
        if let Ok(entry) = LOCAL_MACHINE.open(ENTRY) {
            let program = entry.get_string(REMOVER)?;
            drive(Path::new(&program), "-u", || Ok(!endpoint::installed()?))?;
        }
    } else if endpoint::installed()? {
        let (label, hidden) = settings::former_cable()
            .unwrap_or_else(|| (endpoint::MAKER_LABEL.to_owned(), Vec::new()));
        endpoint::label(&label)?;
        endpoint::hide(&hidden)?;
    }
    settings::forget()
}

fn drive(program: &Path, mode: &str, done: impl Fn() -> Result<bool>) -> Result<()> {
    let status = Command::new(program).args([mode, "-h"]).status()?;
    let limit = Instant::now() + LIMIT;
    while !done()? {
        if Instant::now() > limit {
            return Err(format!("VB-CABLE setup {mode} changed nothing, {status}").into());
        }
        sleep(PAUSE);
    }
    Ok(())
}
