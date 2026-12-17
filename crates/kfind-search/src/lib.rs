//! Parallel file traversal, decoding, and result collection.

mod executor;
mod input;
mod record_memory;
pub mod resources;
mod walker;

#[cfg(test)]
mod executor_tests;

pub use executor::{
    ExecutionOptions, ResultOrder, SearchConfig, SearchEvent, SearchIssue, SearchIssueKind,
    SearchRunError, SearchSummary, execute_search, execute_search_with_stdin,
};
pub use input::{
    CollectionError, DocumentHeader, FileMatchEvidence, FileSearchResult, InputEncoding,
    InputFormatSelection, InputOptions, InputSearchError, InputSearcher, RecordFile, RecordSource,
    SearchLine, SearchLineKind, SearchRecord, document_header, search_path, search_reader,
};
pub use kfind_matcher::structured::{InputFormat, InputScope, SearchProgram};
pub use walker::walk_files;
pub use walker::{WalkConfigError, WalkOptions, build_walker, resolve_search_paths};

/// Render external text on one terminal line without changing source offsets.
pub fn terminal_text(text: &str) -> impl std::fmt::Display + '_ {
    struct TerminalText<'a>(&'a str);
    impl std::fmt::Display for TerminalText<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let mut start = 0;
            for (index, ch) in self.0.char_indices().filter(|(_, ch)| ch.is_control()) {
                f.write_str(&self.0[start..index])?;
                match ch {
                    '\n' => f.write_str("\\n")?,
                    '\r' => f.write_str("\\r")?,
                    '\t' => f.write_str("\\t")?,
                    _ => write!(f, "\\u{{{:04X}}}", u32::from(ch))?,
                }
                start = index + ch.len_utf8();
            }
            f.write_str(&self.0[start..])
        }
    }
    TerminalText(text)
}
