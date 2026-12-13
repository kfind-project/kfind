//! KSL 표적 원문에 대해 체언, 활용, 지정사 경로를 각각 확인한다.
use kfind_data::{COMPONENT_RESOURCE_SOURCE_DIGEST, decode_component_resource};
use kfind_morph::ConstraintResolver;
use std::{io, sync::Arc};

fn main() {
    let path = std::env::args().nth(1).expect("compact component path");
    let resource = decode_component_resource(
        &path,
        std::fs::read(&path).unwrap(),
        &COMPONENT_RESOURCE_SOURCE_DIGEST,
    )
    .unwrap();
    let resolver = ConstraintResolver::new(Arc::new(resource));
    for row in io::stdin().lines() {
        let row = row.unwrap();
        let (id, token) = row.split_once('\t').expect("ID and target surface");
        let nominal = resolver.has_attested_nominal_with_verified_particles(token);
        let predicate = resolver.has_attested_predicate_ending_path(token);
        let copula = resolver.has_explicit_copula_after_nominal(token);
        println!("{id}\t{nominal}\t{predicate}\t{copula}");
    }
}
