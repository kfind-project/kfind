//! Per-occurrence witnesses. Only the rule name participates in public identity.
use crate::RuleId;
use kfind_data::evidence::Auxiliary;
use std::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    sync::Arc,
};

#[derive(Clone)]
pub struct RuleIdStorage(Value);

#[derive(Clone)]
enum Value {
    Static(&'static str),
    Owned(Box<str>),
    Verified(Arc<Observed>),
}

#[derive(Clone)]
struct Observed {
    name: Box<str>,
    relations: Vec<u16>,
    links: Option<Arc<[Auxiliary]>>,
}

impl RuleIdStorage {
    pub(super) const fn borrowed(s: &'static str) -> Self {
        Self(Value::Static(s))
    }
    pub(super) fn owned(s: Box<str>) -> Self {
        Self(Value::Owned(s))
    }
    pub(super) fn name(&self) -> &str {
        match &self.0 {
            Value::Static(s) => s,
            Value::Owned(s) => s,
            Value::Verified(p) => &p.name,
        }
    }
    pub(super) fn capacity(&self) -> usize {
        match &self.0 {
            Value::Static(_) => 0,
            _ => self.name().len(),
        }
    }
    fn observe(&mut self) -> &mut Observed {
        if !matches!(self.0, Value::Verified(_)) {
            self.0 = Value::Verified(Arc::new(Observed {
                name: self.name().into(),
                relations: vec![],
                links: None,
            }));
        }
        let Value::Verified(p) = &mut self.0 else {
            unreachable!()
        };
        Arc::make_mut(p)
    }
}

impl RuleId {
    pub(crate) fn record_relation(&mut self, index: u16) {
        let ids = &mut self.0.observe().relations;
        if let Err(at) = ids.binary_search(&index) {
            ids.insert(at, index);
        }
    }
    pub(crate) fn relations(&self) -> &[u16] {
        if let Value::Verified(p) = &self.0.0 {
            &p.relations
        } else {
            &[]
        }
    }
    #[doc(hidden)]
    pub fn retain_links(&mut self, links: Arc<[Auxiliary]>) {
        self.0.observe().links = Some(links);
    }
    #[doc(hidden)]
    pub fn links(&self) -> Option<&[Auxiliary]> {
        if let Value::Verified(p) = &self.0.0 {
            p.links.as_deref()
        } else {
            None
        }
    }
    #[doc(hidden)]
    pub fn merge_proof(&mut self, other: &Self) {
        if let Value::Verified(p) = &other.0.0 {
            for &id in &p.relations {
                self.record_relation(id);
            }
            if let Some(links) = &p.links {
                if let Some(existing) = self.links() {
                    if existing != links.as_ref() {
                        let mut joined = existing.to_vec();
                        for link in links.iter() {
                            if !joined.contains(link) {
                                joined.push(link.clone());
                            }
                        }
                        joined.sort_by_key(|l| {
                            (
                                l.host.start,
                                l.auxiliary.start,
                                l.auxiliary.end,
                                l.relation,
                                l.ending,
                            )
                        });
                        self.retain_links(joined.into());
                    }
                } else {
                    self.retain_links(links.clone());
                }
            }
        }
    }
}
impl fmt::Debug for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RuleId").field(&self.as_str()).finish()
    }
}
impl PartialEq for RuleId {
    fn eq(&self, o: &Self) -> bool {
        self.as_str() == o.as_str()
    }
}
impl Eq for RuleId {}
impl PartialOrd for RuleId {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for RuleId {
    fn cmp(&self, o: &Self) -> Ordering {
        self.as_str().cmp(o.as_str())
    }
}
impl Hash for RuleId {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_str().hash(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::DefaultHasher;

    #[test]
    fn identical_public_paths_retain_only_local_witnesses() {
        let name = RuleId::from_static("structural.compound-verb");
        let hash = |rule: &RuleId| {
            let mut h = DefaultHasher::new();
            rule.hash(&mut h);
            h.finish()
        };
        let mut first = name.clone();
        let mut second = name.clone();
        first.record_relation(7);
        second.record_relation(3);
        let mut dropped = first.clone();
        dropped.record_relation(8);
        for (mut a, b) in [(first.clone(), second.clone()), (second, first)] {
            a.merge_proof(&b);
            assert_eq!(a.relations(), [3, 7]);
            assert_eq!(a.cmp(&name), Ordering::Equal);
            assert_eq!(hash(&a), hash(&name));
            assert_eq!(a, name);
        }
        assert!(name.relations().is_empty());
        assert!(name.links().is_none());
    }
}
