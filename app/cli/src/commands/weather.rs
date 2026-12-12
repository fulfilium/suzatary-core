//! `suzatary weather`: the one line the briefing reads, from the stores of the declared weather
//! plugins, which carry any warning about an untrusted feed, since nobody sees stderr.

use std::path::Path;

use suzatary_services::weather::Weather as _;

use crate::instance;

pub fn run(path: &Path) -> anyhow::Result<()> {
    let instance = instance::Instance::open(path)?;
    println!("{}", instance.weather().today()?);
    Ok(())
}
