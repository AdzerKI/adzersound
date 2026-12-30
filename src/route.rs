use crate::{Result, endpoint, settings};

pub fn to_receiver() -> Result<()> {
    if endpoint::on_cable() {
        return Ok(());
    }
    settings::set_output(&endpoint::current()?)?;
    endpoint::select(&endpoint::cable()?.get_id()?)
}

pub fn to_computer() -> Result<()> {
    if !endpoint::on_cable() {
        return Ok(());
    }
    let back = settings::output().and_then(|id| endpoint::select(&id));
    back.or_else(|_| match endpoint::own()?.first() {
        Some((id, _)) => endpoint::select(id),
        None => Ok(()),
    })
}
