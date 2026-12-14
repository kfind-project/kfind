//! Document regions searchable with a prepared kfind matcher.

use kfind::{InputScope, ProjectedMatch, SearchMatcher, SearchProgress, SourceOptions};
use std::time::Instant;

mod office;
mod pdf;

#[derive(Debug, PartialEq)]
pub enum Location {
    Pdf {
        page: usize,
        bounds: [f64; 4],
    },
    Xml {
        part: String,
        paragraph: usize,
        cells: Vec<Cell>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub table: usize,
    pub row: usize,
    pub column: usize,
}

#[derive(Debug)]
pub struct Region {
    pub location: Location,
    pub text: String,
}

impl Region {
    pub fn visit(
        &self,
        matcher: &SearchMatcher,
        emit: impl FnMut(ProjectedMatch) -> bool,
    ) -> SearchProgress {
        matcher.visit_matches(
            &self.text,
            SourceOptions {
                scope: InputScope::Raw,
                details: true,
                extension: "",
                limit: None,
            },
            emit,
        )
    }
}

#[derive(Debug)]
pub struct Document {
    pub id: String,
    pub regions: Vec<Region>,
    pub pages_without_text: Vec<usize>,
}

#[derive(Debug)]
pub struct Limits {
    pub input_bytes: usize,
    pub decoded_bytes: usize,
    pub objects: usize,
    pub pages: usize,
    pub regions: usize,
    pub deadline: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Limit,
    Encrypted,
    Unsupported,
    Invalid,
}

struct Extraction<'a> {
    limits: &'a Limits,
    remaining: usize,
    objects: usize,
    document: Document,
}

impl Extraction<'_> {
    fn charge(&mut self, count: usize) -> Result<(), Error> {
        self.check()?;
        self.objects = self.objects.checked_sub(count).ok_or(Error::Limit)?;
        Ok(())
    }

    fn check(&self) -> Result<(), Error> {
        if self
            .limits
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Err(Error::Limit);
        }
        Ok(())
    }

    fn push(&mut self, text: String, location: Location) -> Result<(), Error> {
        self.check()?;
        if text.trim().is_empty() {
            return Ok(());
        }
        if self.document.regions.len() >= self.limits.regions {
            return Err(Error::Limit);
        }
        self.remaining = self.remaining.checked_sub(text.len()).ok_or(Error::Limit)?;
        self.document.regions.push(Region { text, location });
        Ok(())
    }
}

pub fn extract(id: String, bytes: &[u8], limits: &Limits) -> Result<Document, Error> {
    if bytes.len() > limits.input_bytes {
        return Err(Error::Limit);
    }
    let mut out = Extraction {
        limits,
        remaining: limits.decoded_bytes,
        objects: limits.objects,
        document: Document {
            id,
            regions: vec![],
            pages_without_text: vec![],
        },
    };
    out.check()?;
    if bytes.starts_with(b"%PDF-") {
        pdf::read(bytes, &mut out)?;
    } else if bytes.starts_with(b"PK\x03\x04") {
        office::read(bytes, &mut out)?;
    } else {
        return Err(Error::Unsupported);
    }
    out.check()?;
    Ok(out.document)
}
