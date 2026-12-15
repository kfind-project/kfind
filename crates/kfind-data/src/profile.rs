use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceProfile {
    Minimal,
    Standard,
    Full,
}

impl std::str::FromStr for ResourceProfile {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "minimal" => Ok(Self::Minimal),
            "standard" => Ok(Self::Standard),
            "full" => Ok(Self::Full),
            _ => Err("expected minimal, standard or full"),
        }
    }
}

impl ResourceProfile {
    #[must_use]
    pub fn resources(self) -> &'static [&'static str] {
        const ALL: [&str; 4] = [
            "fullPos",
            "enrichedPredicates",
            "component",
            "predicateFrames",
        ];
        match self {
            Self::Minimal => &[],
            Self::Standard => &ALL[..3],
            Self::Full => &ALL,
        }
    }
    pub fn verify(self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.verify_sha256(name, &format!("{:x}", Sha256::digest(bytes)))
    }

    /// Check the digest computed by the host over its private installation buffer.
    pub fn verify_sha256(self, name: &str, digest: &str) -> Result<(), String> {
        if !self.resources().contains(&name) {
            return Err(format!("{name} requires a different resource profile"));
        }
        let expected = match name {
            "fullPos" => include_str!("../../../data/generated/full-pos.sha256"),
            "component" => {
                include_str!("../../../data/generated/morphology-component-compact.sha256")
            }
            "predicateFrames" => include_str!("../../../data/generated/predicate-frames.sha256"),
            "enrichedPredicates" => {
                include_str!("../../../data/generated/enriched-predicates.sha256")
            }
            _ => return Err(format!("unknown resource {name}")),
        };
        if digest != expected.trim() {
            return Err(format!(
                "{name}: SHA-256 mismatch, reinstall kfind {} data",
                env!("CARGO_PKG_VERSION")
            ));
        }
        Ok(())
    }
}
