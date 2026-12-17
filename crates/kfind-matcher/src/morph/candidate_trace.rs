use super::{MatchMetadata, MorphMatcher, StructuralCache};
use std::fmt::Write;

impl MorphMatcher {
    /// Replays anchor programs starting at a UTF-8 byte offset. Only the first
    /// observed competition decision is available after short-circuiting.
    pub fn trace_candidates(&self, text: &str, at: usize, limit: usize) -> String {
        let bytes = text.as_bytes();
        let final_hits = self.find_all_with_meta(bytes);
        let mut cache = StructuralCache::default();
        let mut output = String::new();
        let mut count = 0;
        for hit in self.anchor_hits(bytes, 0).filter(|h| h.span.start == at) {
            for program in self.anchor_programs.get(hit.anchor_index) {
                if count == limit {
                    output.push_str("truncated=true\n");
                    return output;
                }
                count += 1;
                write!(
                    output,
                    "anchor={:?} atom={} program={} ",
                    hit.span, program.atom_index, program.program_index
                )
                .unwrap();
                let Some(mut candidate) = self.execute_program_without_decision(
                    bytes,
                    &hit,
                    program,
                    MatchMetadata::Provenance,
                    &mut cache,
                ) else {
                    output.push_str(
                        "generated=false policy=not-run competition=not-run included=false\n",
                    );
                    continue;
                };
                let atom = &self.plan.atoms[program.atom_index];
                let branch = &atom.programs[program.program_index];
                cache.observation = Some(String::new());
                let accepted = self.accepts_program(
                    bytes,
                    &mut candidate,
                    branch,
                    atom,
                    program.policy,
                    &mut cache,
                );
                let observed = cache.observation.take().unwrap();
                let span = &candidate.verified;
                let included = accepted
                    && final_hits.iter().flat_map(|m| &m.atoms).any(|a| {
                        a.core == span.core
                            && a.token == span.token
                            && span.origins.iter().any(|origin| a.origins.contains(origin))
                    });
                writeln!(output, "generated=true analysis={:?} policy={accepted} competition={} included={included}", candidate.consumed,
                    if observed.is_empty() { "not-run" } else { &observed }).unwrap();
            }
        }
        output.push_str("truncated=false\n");
        output
    }
}
