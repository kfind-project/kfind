//! Compact component에서 동일 문맥의 구조 격자와 후보 검증 비용을 분리한다.
use kfind_data::{COMPONENT_RESOURCE_SOURCE_DIGEST, DataFinePos, decode_component_resource};
use kfind_morph::{
    BoundedTokenContext, CandidateSpans, CandidateTokenRelation, ComponentCapability,
    ConstraintResolver, DEFAULT_LATTICE_NODE_LIMIT, MorphContinuation, QueryMorphPattern,
};
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

fn ns<T>(times: u32, mut operation: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    for _ in 0..times {
        black_box(operation());
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(times)
}

fn main() {
    let path = std::env::args().nth(1).expect("compact component path");
    let resource = decode_component_resource(
        &path,
        std::fs::read(&path).unwrap(),
        &COMPONENT_RESOURCE_SOURCE_DIGEST,
    )
    .unwrap();
    let resolver = ConstraintResolver::new(Arc::new(resource));
    for (head, token) in [
        ("쇼핑백", "쇼핑배를"),
        ("쇼핑백", "쇼핑백을"),
        ("노트북", "노트부는"),
        ("노트북", "노트북은"),
    ] {
        let context = BoundedTokenContext {
            previous: Some("새"),
            current: token,
            next: Some("샀다"),
            next_separated_by_list_punctuation: false,
        };
        let patterns = [QueryMorphPattern {
            token_relation: CandidateTokenRelation::PrefixWithContinuation,
            component_capability: ComponentCapability::SourceAndRuntime,
            continuation: MorphContinuation::NominalParticles,
            ..QueryMorphPattern::new(DataFinePos::Nng, head)
        }];
        let spans = CandidateSpans {
            core: 0..head.len(),
            anchor: 0..head.len(),
            consumed: 0..token.len(),
            token: 0..token.len(),
        };
        let prepare = |expanded| {
            resolver
                .prepare_token_graph_for_candidate(
                    black_box(token),
                    DEFAULT_LATTICE_NODE_LIMIT,
                    false,
                    expanded,
                )
                .unwrap()
        };
        let graph = Arc::new(prepare(true));
        let select = || {
            resolver
                .prepare_context_with_token_graph(black_box(context), Arc::clone(&graph))
                .unwrap()
        };
        let prepared = select();
        let resolve = || prepared.resolve_candidate(black_box(spans.clone()), &patterns);
        let fresh = || {
            resolver.resolve_candidate(
                black_box(context),
                spans.clone(),
                &patterns,
                DEFAULT_LATTICE_NODE_LIMIT,
            )
        };
        assert_eq!(resolve(), fresh(), "{token}");
        let base = ns(1000, || prepare(false));
        let expanded = ns(1000, || prepare(true));
        let selection = ns(1000, select);
        let complete = ns(1000, fresh);
        for count in [1, 8, 64] {
            let elapsed = ns(1000, || {
                for _ in 0..count {
                    black_box(resolve());
                }
            });
            println!(
                "{token}\t{count}\t{}\t{base}\t{expanded}\t{selection}\t{complete}\t{elapsed}",
                graph.memory_usage()
            );
        }
    }
}
