//! Read-only views of rule and dictionary evidence for a single origin.
use serde::Serialize;
use std::ops::Range;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocatedEvidence {
    pub basis: &'static str,
    pub alternation: Option<&'static str>,
    pub applied_changes: Vec<&'static str>,
    pub prefinals: Vec<&'static str>,
    pub ending: Option<Ending>,
    pub coordinates: Coordinates,
    pub compound: Vec<CompoundProof>,
    pub auxiliaries: Vec<AuxiliaryProof>,
    pub following: Vec<Following>,
    pub coverage: Coverage,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Coordinates {
    pub prefinals: Vec<Location>,
    pub ending: Option<Location>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Location {
    pub status: &'static str,
    pub range: Option<Range<usize>>,
    pub reason: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompoundProof {
    pub head: &'static str,
    pub lemma: &'static str,
    pub first: &'static str,
    pub position: &'static str,
    pub connective: &'static str,
    pub evidence: &'static str,
    pub first_stem: Location,
    pub connection: Location,
    pub head_form: Location,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuxiliaryProof {
    pub host_lemma: Box<str>,
    pub host: Range<usize>,
    pub auxiliary: Range<usize>,
    pub relation: &'static str,
    pub evidence: &'static str,
    pub ending: Option<&'static str>,
    pub analyses: Vec<Following>,
    pub reason: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Following {
    pub lemma: &'static str,
    pub form: Location,
    pub applied_changes: Vec<&'static str>,
    pub prefinals: Vec<&'static str>,
    pub ending: Option<Ending>,
    pub coordinates: Coordinates,
}

impl LocatedEvidence {
    pub fn map_ranges<E>(
        &mut self,
        mut map: impl FnMut(&mut Range<usize>) -> Result<(), E>,
    ) -> Result<(), E> {
        fn locations(c: &mut Coordinates) -> impl Iterator<Item = &mut Location> {
            c.prefinals.iter_mut().chain(&mut c.ending)
        }
        for link in &mut self.auxiliaries {
            map(&mut link.host)?;
            map(&mut link.auxiliary)?;
        }
        for point in locations(&mut self.coordinates)
            .chain(
                self.compound
                    .iter_mut()
                    .flat_map(|c| [&mut c.first_stem, &mut c.connection, &mut c.head_form]),
            )
            .chain(
                self.following
                    .iter_mut()
                    .chain(self.auxiliaries.iter_mut().flat_map(|a| &mut a.analyses))
                    .flat_map(|p| {
                        std::iter::once(&mut p.form).chain(locations(&mut p.coordinates))
                    }),
            )
        {
            if let Some(range) = &mut point.range {
                map(range)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MorphologyEvidence {
    pub basis: &'static str,
    pub alternation: Option<&'static str>,
    pub applied_changes: Vec<&'static str>,
    pub prefinals: Vec<&'static str>,
    pub ending: Option<Ending>,
    pub compound: Vec<Compound>,
    pub auxiliaries: Vec<Auxiliary>,
    pub coverage: Coverage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Auxiliary {
    pub host_lemma: Box<str>,
    pub host: std::ops::Range<usize>,
    pub auxiliary: std::ops::Range<usize>,
    pub relation: &'static str,
    pub evidence: &'static str,
    pub ending: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ending {
    pub canonical: String,
    pub category: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Compound {
    pub head: &'static str,
    pub lemma: &'static str,
    pub position: &'static str,
    pub first: &'static str,
    pub connective: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub inflection: &'static str,
    pub compound: &'static str,
    pub auxiliaries: &'static str,
    pub reasons: Vec<&'static str>,
}
