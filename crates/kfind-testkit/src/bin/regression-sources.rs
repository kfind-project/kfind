//! Export distinct regression texts for comparison with incoming natural documents.
use std::collections::BTreeSet;
use std::error::Error;
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn Error>> {
    let (cases, warnings) = kfind_testkit::load_morphology_cases()?;
    if !warnings.is_empty() {
        return Err(format!("fixture warnings: {warnings:?}").into());
    }
    let texts: BTreeSet<_> = cases.into_iter().map(|case| case.text).collect();
    let mut out = io::stdout().lock();
    for text in texts {
        out.write_all(text.as_bytes())?;
        out.write_all(&[0])?;
    }
    Ok(())
}
