//! Work counters for a separate Native structured-search profiling build.

#[cfg(feature = "structured-profile")]
use std::sync::atomic::{AtomicU64, Ordering};

macro_rules! counters {
    ($($stage:ident),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Stage { $($stage),+ }

        #[cfg(feature = "structured-profile")]
        static COUNTERS: [(&str, AtomicU64, AtomicU64); [$(stringify!($stage)),+].len()] = [
            $((stringify!($stage), AtomicU64::new(0), AtomicU64::new(0))),+
        ];
    };
}

counters!(
    Parser,
    ParserWorkspaceScan,
    Boundary,
    CommentLexer,
    AnchorRequest,
    AnchorFrontier,
    AnchorHit,
    CandidateVerification,
    ConnectiveReuse,
    ConnectiveVerification,
    CompoundLookup,
    PrecisionDecision,
    PrecisionProjection,
    AuxiliaryAnalysis,
    AuxiliaryReuse,
    ReferenceMarker,
    Decode,
    ReplayRead,
    ReplayWrite,
    AutoMerge,
    SearchEvent,
    StoreFileRead,
    StoreFileWrite,
    CatalogParser,
    CatalogLookup,
    CatalogScreened,
    ReferenceCollectParser,
    RootBlockParser,
    DefinitionProbeParser,
    InlineDestinationParser,
    BoundaryParser,
    PresentationParser,
    BoundaryEvent,
    ProjectionSource,
    IdentityRegion,
    OwnedRegion,
    ProjectionCopy,
    SourceMapping,
    ProjectedMatch,
    ProjectedFragment,
    UnmatchedRegion,
    CommentScan,
);

#[inline]
pub fn record(stage: Stage, bytes: usize) {
    #[cfg(feature = "structured-profile")]
    {
        let (_, calls, amount) = &COUNTERS[stage as usize];
        calls.fetch_add(1, Ordering::Relaxed);
        amount.fetch_add(bytes as u64, Ordering::Relaxed);
    }
    #[cfg(not(feature = "structured-profile"))]
    let _ = (stage, bytes);
}

#[inline]
pub(crate) fn parser(stage: Stage, bytes: usize) {
    record(Stage::Parser, bytes);
    record(stage, bytes);
}

#[cfg(feature = "structured-profile")]
pub fn report() {
    for (label, calls, bytes) in &COUNTERS {
        eprintln!(
            "counter {label} {} {}",
            calls.load(Ordering::Relaxed),
            bytes.load(Ordering::Relaxed)
        );
    }
}
