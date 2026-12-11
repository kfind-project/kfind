use std::cell::Cell;
use std::ops::{ControlFlow, Range};

use pulldown_cmark::{
    BrokenLink, CodeBlockKind, Event, LinkType, Options, Parser, RefDefs, Tag, TagEnd,
};

use super::sentence::SentenceText;
use super::{LogicalRegion, RegionBuilder};

mod chunks;
pub use chunks::RootCodeFence;
pub(super) use chunks::independent_plain_prefix;
pub(super) use chunks::{LocalSyntax, changes_whitespace, local_batches};
pub(super) use chunks::{ends_independent_sentence, independent_blocks, is_independent_line};
pub(super) use chunks::{fenced_block_end, identity_text_prefix, independent_prefix};

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS);

#[derive(Clone, Copy)]
pub(super) enum References<'definitions, 'source> {
    Document,
    Shared(&'definitions RefDefs<'source>),
    DisplayText,
}

/// The display-relevant labels established by a complete reference prepass.
#[doc(hidden)]
pub struct ReferenceCatalog<'a>(Parser<'a>);

impl std::fmt::Debug for ReferenceCatalog<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReferenceCatalog").finish_non_exhaustive()
    }
}

impl<'a> ReferenceCatalog<'a> {
    #[doc(hidden)]
    pub fn from_label_definitions(source: &'a str) -> Self {
        Self(Parser::new_ext(source, OPTIONS))
    }

    pub(super) fn references(&self) -> &RefDefs<'_> {
        self.0.reference_definitions()
    }
}

/// Appends canonical labels whose definitions the block parser accepted.
#[doc(hidden)]
pub fn collect_reference_labels(
    source: &str,
    auto: bool,
    workspace: usize,
    definitions: &mut String,
) -> bool {
    let collect = |section: &str, definitions: &mut String| {
        if !parser_cost_fits(section, workspace) {
            return false;
        }
        let parser = Parser::new_ext(section, OPTIONS);
        let mut cost = parser_cost(definitions);
        for (label, _) in parser.reference_definitions().iter() {
            cost = cost.saturating_add(parser_cost(label) + parser_cost("[]: /\n"));
            if cost > workspace {
                return false;
            }
            definitions.push('[');
            definitions.push_str(label);
            definitions.push_str("]: /\n");
        }
        true
    };
    if auto && source.as_bytes().contains(&b'/') {
        super::comments::auto_sections(source, None).all(|(range, format)| {
            format != super::InputFormat::Markdown || collect(&source[range], definitions)
        })
    } else {
        collect(source, definitions)
    }
}

/// Delimiter-terminated root regions do not define references.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum ReferenceBlock {
    Html(&'static str),
    Fence {
        opening_bytes: usize,
        fence: RootCodeFence,
    },
}

#[doc(hidden)]
pub fn reference_root_block(source: &str, workspace: usize) -> Option<(usize, ReferenceBlock)> {
    let end = source.floor_char_boundary(source.len().min(64 * 1024));
    let prefix = &source[..parser_prefix(&source[..end], workspace)];
    if !prefix.contains(['<', '`', '~']) {
        return None;
    }
    let mut depth = 0usize;
    Parser::new_ext(prefix, OPTIONS)
        .into_offset_iter()
        .find_map(|(event, span)| match event {
            Event::Start(tag) => {
                let block = match (depth, tag) {
                    (0, Tag::HtmlBlock) => delimited_html_end(&source[span.start..], true)
                        .map(|end| (span.start, ReferenceBlock::Html(end))),
                    (0, Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                        RootCodeFence::opening_prefix(&source[span.start..], true).map(
                            |(opening_bytes, fence)| {
                                (
                                    span.start,
                                    ReferenceBlock::Fence {
                                        opening_bytes,
                                        fence,
                                    },
                                )
                            },
                        )
                    }
                    _ => None,
                };
                depth += 1;
                block
            }
            Event::End(_) => {
                depth -= 1;
                None
            }
            _ => None,
        })
}

#[doc(hidden)]
pub fn reference_root_checkpoint(source: &str, workspace: usize) -> usize {
    independent_local_prefix(source, false, true, workspace, |_| true)
}

#[doc(hidden)]
pub fn delimited_html_end(opener: &str, more: bool) -> Option<&'static str> {
    let tail = opener.strip_prefix('<')?;
    if tail.starts_with("!--") {
        return Some("-->");
    }
    if tail.starts_with('?') {
        return Some("?>");
    }
    if tail.starts_with("![CDATA[") {
        return Some("]]>");
    }
    if let Some(declaration) = tail.strip_prefix('!')
        && declaration
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
    {
        return Some(">");
    }
    [
        ("pre", "</pre>"),
        ("script", "</script>"),
        ("style", "</style>"),
        ("textarea", "</textarea>"),
    ]
    .into_iter()
    .find_map(|(name, closing)| {
        let (tag, suffix) = tail.split_at_checked(name.len())?;
        if tag.eq_ignore_ascii_case(name)
            && suffix
                .as_bytes()
                .first()
                .map_or(!more, |byte| byte.is_ascii_whitespace() || *byte == b'>')
        {
            Some(closing)
        } else {
            None
        }
    })
}

pub(super) const DEFAULT_PARSER_WORKSPACE: usize = 16 * 1024 * 1024;

/// Tests the line carrying a potential reference destination. A title may
/// continue on later physical lines.
#[doc(hidden)]
#[must_use]
pub fn possible_reference_destination(mut line: &str) -> bool {
    const LABEL: &str = "reference";
    line = line.trim_start_matches([' ', '\t']);
    let mut candidate = String::with_capacity(line.len() + LABEL.len() + 6);
    let unquoted = line
        .strip_prefix('>')
        .map(|line| line.trim_start_matches([' ', '\t']));
    // The caller has no quote stack for a continuation line.
    if unquoted.is_some_and(|line| line.starts_with('>')) {
        return true;
    }
    for line in std::iter::once(line).chain(unquoted) {
        candidate.clear();
        candidate.push_str("[reference]: ");
        candidate.push_str(line);
        let len = candidate.len();
        let endings = [("x\"", '"'), ("x'", '\''), ("x)", '(')];
        let endings = std::iter::once("").chain(
            endings
                .into_iter()
                .filter_map(|(ending, opening)| line.contains(opening).then_some(ending)),
        );
        for ending in endings {
            candidate.truncate(len);
            candidate.push_str(ending);
            // Only the title can continue, so the original line must
            // contain the destination in its entirety.
            let parser = Parser::new_ext(&candidate, OPTIONS);
            if parser
                .reference_definitions()
                .get(LABEL)
                .is_some_and(|definition| ending.is_empty() || definition.title.is_some())
            {
                return true;
            }
        }
    }
    false
}

/// Independent source regions may each use the parser's input budget.
pub(super) fn fits_parser_budget(source: &str, line_local: bool, workspace: usize) -> bool {
    if parser_cost_fits(source, workspace) {
        return true;
    }
    line_local
        && (chunks::independent_blocks(source).is_some_and(|mut ranges| {
            ranges.all(|range| parser_cost_fits(&source[range], workspace))
        }) || chunks::blocks_with_references(source, workspace).is_some_and(|blocks| {
            blocks
                .ranges(source)
                .all(|range| parser_cost_fits(&source[range], blocks.remaining))
                && Parser::new_ext(&blocks.definitions, OPTIONS)
                    .next()
                    .is_none()
        }))
}

fn parser_cost_fits(source: &str, limit: usize) -> bool {
    source.len() <= limit / MAX_BYTE_COST
        || source.len() <= limit / SOURCE_BYTE_COST && parser_cost(source) <= limit
}

pub(super) fn accepts_inline_destination(
    source: &str,
    placeholder: usize,
    workspace: usize,
) -> bool {
    parser_cost_fits(source, workspace)
        && Parser::new_ext(source, OPTIONS)
            .into_offset_iter()
            .any(|(event, range)| {
                let destination = match event {
                    Event::Start(
                        Tag::Link {
                            link_type: LinkType::Inline,
                            dest_url,
                            ..
                        }
                        | Tag::Image {
                            link_type: LinkType::Inline,
                            dest_url,
                            ..
                        },
                    ) => dest_url,
                    _ => return false,
                };
                destination.as_ref() == "x" && range.contains(&placeholder)
            })
}

const SOURCE_BYTE_COST: usize = 4;
const STRUCTURAL_BYTE_COST: usize = 128;
const MAX_BYTE_COST: usize = SOURCE_BYTE_COST + STRUCTURAL_BYTE_COST;

pub(super) fn parser_cost(source: &str) -> usize {
    // Delimiters can create parser nodes, delimiter stacks, and projection
    // runs. Their cost includes arena capacity growth and coordinate storage.
    let delimiters = source
        .bytes()
        .map(|byte| STRUCTURAL_BYTES[usize::from(byte)])
        .sum::<usize>();
    source
        .len()
        .saturating_mul(SOURCE_BYTE_COST)
        .saturating_add(delimiters.saturating_mul(STRUCTURAL_BYTE_COST))
}

const STRUCTURAL_BYTES: [usize; 256] = {
    let mut counts = [0; 256];
    let delimiters = b"\n*_~[]<>!`&\\|#-+=).";
    let mut index = 0;
    while index < delimiters.len() {
        counts[delimiters[index] as usize] = 1;
        index += 1;
    }
    counts
};

fn parser_prefix(source: &str, workspace: usize) -> usize {
    if source.len() <= workspace / MAX_BYTE_COST {
        return source.len();
    }
    let mut remaining = workspace;
    for (at, byte) in source.bytes().enumerate() {
        let cost = SOURCE_BYTE_COST + STRUCTURAL_BYTES[usize::from(byte)] * STRUCTURAL_BYTE_COST;
        let Some(next) = remaining.checked_sub(cost) else {
            return source.floor_char_boundary(at);
        };
        remaining = next;
    }
    source.len()
}

pub(super) fn visit_regions<B>(
    source: &str,
    line_local: bool,
    preserve_plain_lines: bool,
    workspace: usize,
    catalog: Option<&ReferenceCatalog<'_>>,
    emit: &mut dyn FnMut(LogicalRegion<'_>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let references = catalog.map_or(References::Document, |catalog| {
        References::Shared(catalog.references())
    });
    if line_local {
        if let Some(chunks) = chunks::independent_blocks(source) {
            for range in chunks {
                visit(
                    &source[range.clone()],
                    references,
                    preserve_plain_lines,
                    &mut |mut region| {
                        region.shift_source(range.start);
                        emit(region)
                    },
                )?;
            }
            return ControlFlow::Continue(());
        }
        if let Some(blocks) = chunks::blocks_with_references(source, workspace)
            && blocks
                .ranges(source)
                .all(|range| parser_cost_fits(&source[range], blocks.remaining))
        {
            let mut definitions = Parser::new_ext(&blocks.definitions, OPTIONS);
            if definitions.next().is_none() {
                let references = if catalog.is_some() {
                    references
                } else {
                    References::Shared(definitions.reference_definitions())
                };
                for range in blocks.ranges(source) {
                    visit(
                        &source[range.clone()],
                        references,
                        preserve_plain_lines,
                        &mut |mut region| {
                            region.shift_source(range.start);
                            emit(region)
                        },
                    )?;
                }
                return ControlFlow::Continue(());
            }
        }
    }
    visit(source, references, preserve_plain_lines, emit)
}

fn visit<'source, B>(
    source: &'source str,
    references: References<'_, '_>,
    preserve_plain_lines: bool,
    visit: &mut dyn FnMut(LogicalRegion<'source>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let parser = Parser::new_with_broken_link_callback(
        source,
        OPTIONS,
        Some(|link: BrokenLink<'source>| match references {
            References::Document => None,
            References::Shared(definitions) => definitions
                .get(&link.reference)
                .map(|_| ("".into(), "".into())),
            References::DisplayText => {
                // The explicit label is sufficient to identify the display text.
                matches!(link.link_type, LinkType::Reference | LinkType::Collapsed)
                    .then(|| ("".into(), "".into()))
            }
        }),
    )
    .into_offset_iter();
    visit_events(source, parser, preserve_plain_lines, visit)
}

pub(super) fn visit_local<B>(
    source: &str,
    syntax: LocalSyntax,
    preserve_plain_lines: bool,
    reference_definitions_absent: bool,
    catalog: Option<&ReferenceCatalog<'_>>,
    mut emit: &mut dyn FnMut(LogicalRegion<'_>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    match syntax {
        LocalSyntax::Markdown => {
            let references = if let Some(catalog) = catalog {
                References::Shared(catalog.references())
            } else if reference_definitions_absent {
                References::Document
            } else {
                References::DisplayText
            };
            visit(source, references, preserve_plain_lines, emit)
        }
        LocalSyntax::Code { indentation } => {
            let mut region = RegionBuilder::new(source);
            visit_code_lines(&mut region, 0..source.len(), indentation, &mut emit)?;
            region.flush(&mut emit)
        }
        LocalSyntax::Hidden => ControlFlow::Continue(()),
    }
}

/// Checks whether a locally parsed region has everything it needs for search.
/// A blank line at a root restart point closes the visible paragraph, and
/// reference destinations affect display only when a reference fails to resolve.
pub(super) fn local_search_is_complete(
    source: &str,
    range: &Range<usize>,
    syntax: LocalSyntax,
    preserve_plain_lines: bool,
    reference_definitions_absent: bool,
    workspace: usize,
) -> bool {
    if !matches!(syntax, LocalSyntax::Markdown) {
        return false;
    }
    let body = &source[range.clone()];
    let rest = &source[range.end..];
    if range.start < range.end
        && (SentenceText::independent_plain_prefix(&source[range.start..], body.len())
            == body.len()
            || chunks::independent_inline_prefix_within(&source[range.start..], body.len())
                == body.len())
    {
        return true;
    }
    // A root definition at the checkpoint must remain visible to the parser.
    // An open code or HTML block can consume it despite the physical blank line.
    const LABEL: &str = "kfind-region-checkpoint";
    const CHECKPOINT: &str = "[kfind-region-checkpoint]: /\n";
    let checkpoint = if rest.is_empty() {
        if !parser_cost_fits(body, workspace) {
            return false;
        }
        None
    } else {
        if !body.ends_with('\n')
            || !body
                .lines()
                .next_back()
                .is_some_and(|line| line.trim_matches([' ', '\t']).is_empty())
            || rest.starts_with([' ', '\t'])
            || memchr::memchr2_iter(b'k', b'K', body.as_bytes()).any(|start| {
                body.as_bytes()
                    .get(start..start + LABEL.len())
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(LABEL.as_bytes()))
            })
        {
            return false;
        }
        // Account for the parser input and the assembled checkpoint string in one scan.
        if !parser_cost_fits(
            body,
            workspace.saturating_sub(parser_cost(CHECKPOINT) + body.len()),
        ) {
            return false;
        }
        Some(format!("{body}{CHECKPOINT}"))
    };
    let missing_link = Cell::new(false);
    let parser = Parser::new_with_broken_link_callback(
        checkpoint.as_deref().unwrap_or(body),
        OPTIONS,
        Some(|_: BrokenLink<'_>| {
            missing_link.set(true);
            None
        }),
    );
    if checkpoint.is_some()
        && !parser
            .reference_definitions()
            .get(LABEL)
            .is_some_and(|definition| definition.span.start == body.len())
    {
        return false;
    }
    let list_may_continue = preserve_plain_lines && checkpoint.is_some() && list_can_continue(rest);
    if !list_may_continue
        && (reference_definitions_absent || memchr::memchr(b'[', body.as_bytes()).is_none())
    {
        return true;
    }
    let content_end = body.trim_ascii_end().len();
    let mut trailing_list = false;
    if parser.into_offset_iter().any(|(event, span)| {
        if !list_may_continue {
            return false;
        }
        // A later item can change the last list's paragraph events.
        // A closed root paragraph or earlier list cannot continue past the checkpoint.
        match event {
            Event::Start(Tag::List(_)) if span.end >= content_end && span.start < content_end => {
                trailing_list = true;
                false
            }
            Event::SoftBreak | Event::HardBreak => trailing_list,
            _ => false,
        }
    }) {
        return false;
    }
    reference_definitions_absent || !missing_link.get()
}

fn list_can_continue(source: &str) -> bool {
    let Some(line) = source.split_inclusive('\n').find(|line| !blank_line(line)) else {
        return true;
    };
    if line.starts_with([' ', '\t']) {
        return true;
    }
    let bytes = line.as_bytes();
    let digits = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let marker_end = match bytes.get(digits) {
        Some(b'.' | b')') if digits != 0 => digits + 1,
        Some(b'+' | b'-' | b'*') if digits == 0 => 1,
        None => return true,
        _ => return false,
    };
    bytes
        .get(marker_end)
        .is_none_or(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

pub(super) fn independent_local_prefix(
    source: &str,
    preserve_plain_lines: bool,
    reference_definitions_absent: bool,
    workspace: usize,
    can_restart: impl Fn(&str) -> bool,
) -> usize {
    let mut end = chunks::local_batch_len(source);
    if end == source.len() || source[end..].starts_with([' ', '\t']) {
        end = earlier_root_checkpoint(source, end);
    }
    let first = end;
    let settled = |end| {
        local_search_is_complete(
            source,
            &(0..end),
            LocalSyntax::Markdown,
            preserve_plain_lines,
            reference_definitions_absent,
            workspace,
        ) && can_restart(&source[..end])
    };
    while end > 0 && end < source.len() {
        if settled(end) {
            return end;
        }
        // Geometric backoff keeps failed parser probes linear in the batch size.
        end = earlier_root_checkpoint(source, source.floor_char_boundary(end / 2));
    }
    let max = source.floor_char_boundary(source.len().min(workspace / SOURCE_BYTE_COST));
    if first >= max {
        return 0;
    }
    let mut boundary = source[..first].rfind('\n').map_or(0, |at| at + 1);
    let mut next_probe = first + 1;
    let mut last = None;
    for line in source[boundary..max].split_inclusive('\n') {
        boundary += line.len();
        if boundary > first
            && boundary < source.len()
            && blank_line(line)
            && !source[boundary..].starts_with([' ', '\t'])
        {
            if boundary >= next_probe {
                if settled(boundary) {
                    return boundary;
                }
                // An internal blank line can precede the closing delimiter.
                // Keep the total parser input linear in the final prefix.
                next_probe = boundary.saturating_mul(2);
                last = None;
            } else {
                last = Some(boundary);
            }
        }
    }
    last.filter(|&boundary| settled(boundary)).unwrap_or(0)
}

fn earlier_root_checkpoint(source: &str, mut boundary: usize) -> usize {
    source[..boundary]
        .split_inclusive('\n')
        .rev()
        .find_map(|line| {
            let end = boundary;
            boundary -= line.len();
            (end < source.len() && !source[end..].starts_with([' ', '\t']) && blank_line(line))
                .then_some(end)
        })
        .unwrap_or(0)
}

fn blank_line(line: &str) -> bool {
    line.ends_with('\n') && line.trim_matches([' ', '\t', '\r', '\n']).is_empty()
}

pub(super) fn independent_inline_prefix(source: &str, workspace: usize) -> usize {
    let end = source.floor_char_boundary(source.len().min(64 * 1024));
    let allowed = parser_prefix(&source[..end], workspace);
    chunks::independent_inline_prefix_within(source, allowed)
}

fn visit_code_lines<'source, B>(
    region: &mut RegionBuilder<'source>,
    range: Range<usize>,
    indentation: usize,
    mut visit: impl FnMut(LogicalRegion<'source>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut start = range.start;
    for line in region.slice(range).split_inclusive('\n') {
        let end = start + line.len();
        let margin = line
            .bytes()
            .take(indentation)
            .take_while(|byte| *byte == b' ')
            .count();
        region.source(start + margin..end);
        if line.ends_with('\n') {
            region.flush(&mut visit)?;
        }
        start = end;
    }
    ControlFlow::Continue(())
}

fn visit_events<'source, B>(
    source: &'source str,
    events: impl IntoIterator<Item = (Event<'source>, Range<usize>)>,
    preserve_plain_lines: bool,
    mut visit: impl FnMut(LogicalRegion<'source>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut region = RegionBuilder::new(source);
    let mut sentence = SentenceText::default();
    let mut code_block = false;
    let mut join_line_breaks = true;
    for (event, range) in events {
        match event {
            Event::Start(Tag::Paragraph) => {
                region.flush(&mut visit)?;
                sentence = SentenceText::default();
                join_line_breaks = !preserve_plain_lines
                    || source[range].contains(['*', '_', '~', '[', '`', '&', '<', '\\']);
            }
            Event::End(TagEnd::Paragraph) => {
                region.flush(&mut visit)?;
                sentence = SentenceText::default();
                join_line_breaks = true;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                region.flush(&mut visit)?;
                sentence = SentenceText::default();
                code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                region.flush(&mut visit)?;
                code_block = false;
            }
            Event::Start(
                Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. },
            )
            | Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            )
            | Event::TaskListMarker(_) => {}
            Event::Text(_) if code_block => {
                visit_code_lines(&mut region, range, 0, &mut visit)?;
            }
            Event::Text(text) => {
                let raw = &source[range.clone()];
                if raw == text.as_ref() {
                    sentence.source(&mut region, range);
                } else if raw.strip_prefix('\\') == Some(text.as_ref()) {
                    sentence.source(&mut region, range.start + 1..range.end);
                } else {
                    sentence.replacement(&mut region, range, text.as_ref());
                }
            }
            Event::Code(_) => {
                sentence = SentenceText::default();
                let raw = &source[range.clone()];
                let fence = raw.bytes().take_while(|byte| *byte == b'`').count();
                let mut body = range.start + fence..range.end - fence;
                let content = &source[body.clone()];
                if content.starts_with([' ', '\r', '\n'])
                    && content.ends_with([' ', '\r', '\n'])
                    && !content.chars().all(char::is_whitespace)
                {
                    body.start += if content.starts_with("\r\n") { 2 } else { 1 };
                    body.end -= if content.ends_with("\r\n") { 2 } else { 1 };
                }
                region.source(body);
            }
            Event::SoftBreak | Event::HardBreak if join_line_breaks => {
                sentence.line_break(&mut region, range);
            }
            Event::InlineHtml(html) if html.starts_with("<!--") => {
                region.flush(&mut visit)?;
                sentence = SentenceText::default();
            }
            Event::InlineHtml(html) => {
                let name = html
                    .trim_start_matches(['<', '/'])
                    .split([' ', '\t', '\r', '\n', '/', '>'])
                    .next();
                if let Some(name) = name {
                    if name.eq_ignore_ascii_case("br") {
                        sentence.line_break(&mut region, range);
                    } else if [
                        "div", "p", "section", "article", "header", "footer", "ul", "ol", "li",
                        "table", "tr", "td", "th", "pre", "hr", "h1", "h2", "h3", "h4", "h5", "h6",
                    ]
                    .iter()
                    .any(|tag| name.eq_ignore_ascii_case(tag))
                    {
                        region.flush(&mut visit)?;
                        sentence = SentenceText::default();
                    }
                }
            }
            _ => {
                region.flush(&mut visit)?;
                sentence = SentenceText::default();
            }
        }
    }
    region.flush(&mut visit)
}

#[cfg(test)]
mod completion_tests {
    use super::DEFAULT_PARSER_WORKSPACE;
    use super::{
        LocalSyntax, ReferenceCatalog, collect_reference_labels, independent_local_prefix,
        independent_plain_prefix, local_search_is_complete,
    };

    #[test]
    fn auto_reference_catalog_uses_definitions_from_markdown_sections() {
        let source = concat!(
            "[첫 레이블]: /plain\n\n",
            "/*\n\n[주석 레이블]: /comment\n\n*/\n\n",
            "- [목록   레이블]: /list\n",
        );
        let mut labels = String::new();
        assert!(collect_reference_labels(
            source,
            true,
            DEFAULT_PARSER_WORKSPACE,
            &mut labels
        ));
        let catalog = ReferenceCatalog::from_label_definitions(&labels);
        let definitions = catalog.references();
        assert!(definitions.get("첫 레이블").is_some());
        assert!(definitions.get("목록 레이블").is_some());
        assert!(definitions.get("주석 레이블").is_none());
    }

    #[test]
    fn indented_lookahead_keeps_the_previous_root_checkpoint() {
        let root = "# 제목\n본문을 이어 쓴다.\n\n";
        let list = "- 목록입니다.\n\n";
        for indent in [" ", "    ", "\t"] {
            for tail in ["", &"계속되는 내용 ".repeat(8_000)] {
                let source = format!("{root}{list}{indent}이어서 들여쓴 문단 {tail}");
                assert_eq!(
                    independent_local_prefix(
                        &source,
                        true,
                        false,
                        DEFAULT_PARSER_WORKSPACE,
                        |_| true
                    ),
                    root.len(),
                );
            }
        }
        let source = format!("{root}{list}다음 문단");
        assert_eq!(
            independent_local_prefix(&source, true, false, DEFAULT_PARSER_WORKSPACE, |_| true),
            root.len() + list.len(),
        );
        let source = format!("```md\n{root}{list}    아직 열린 코드");
        assert_eq!(
            independent_local_prefix(&source, true, false, DEFAULT_PARSER_WORKSPACE, |_| true),
            0,
        );
    }

    #[test]
    fn local_restart_can_extend_past_the_target_batch() {
        let rows = "| 이름 | 색 정보 |\n".repeat(4_500);
        let source = format!("{rows}\n새 문단\n");
        assert_eq!(
            independent_local_prefix(&source, true, false, DEFAULT_PARSER_WORKSPACE, |_| true),
            rows.len() + 1,
        );
        let fence = format!("```text\n{source}");
        assert_eq!(
            independent_local_prefix(&fence, true, false, DEFAULT_PARSER_WORKSPACE, |_| true),
            0,
        );
    }

    #[test]
    fn local_restart_checks_past_an_internal_blank_line() {
        let block = format!(
            "<?\n{}\n아직 열린 상태\n?>\n\n",
            "긴 HTML 본문입니다.\n".repeat(4_500)
        );
        let source = format!("{block}독립된 다음 문단\n\n마지막 문단");
        let end =
            independent_local_prefix(&source, false, false, DEFAULT_PARSER_WORKSPACE, |_| true);
        assert!(end >= block.len() && end < source.len(), "{end}");
    }

    #[test]
    fn plain_sentence_restart_can_precede_local_markup() {
        for sentence in [
            "Something happened!\t",
            "사용자가 입력을 검증했다.”\u{a0} ",
            "감사합니다. ",
        ] {
            let body = sentence.repeat(2_000);
            let source = format!("{body}이어서 **검색**한다.");
            let end = independent_plain_prefix(&source);
            assert!(end != 0 && end <= body.len(), "{end}");
            assert!(local_search_is_complete(
                &source,
                &(0..end),
                LocalSyntax::Markdown,
                false,
                false,
                DEFAULT_PARSER_WORKSPACE,
            ));
        }

        for source in [
            "    코드 블록이다. 이어진다.",
            "앞에서 `구분자를 열었다. 이어진다.",
            "이것은 *강조가 끝나지 않았다. 이어진다.",
            "괄호 안의 단어(foo.bar)다",
            "중간에는 마침표가 없다",
        ] {
            assert_eq!(independent_plain_prefix(source), 0, "{source}");
        }
    }

    #[test]
    fn blank_lines_require_a_root_restart_and_resolved_links() {
        let body = "- [ ] **사용자** [문서][entry]\n> `본문`\n\n[entry]: /guide\n\n";
        let rest = "- 다음 항목\n";
        for (body, rest, expected) in [
            (body, rest, true),
            ("[문서][entry]\n\n", "[entry]: /guide\n", false),
            ("```md\n[문서][entry]\n\n", "```\n", false),
            ("<!--\n본문\n\n", "-->\n", false),
            (body, "  이전 항목의 문단\n", false),
        ] {
            let source = format!("{body}{rest}");
            assert_eq!(
                local_search_is_complete(
                    &source,
                    &(0..body.len()),
                    LocalSyntax::Markdown,
                    true,
                    false,
                    DEFAULT_PARSER_WORKSPACE
                ),
                expected,
                "{source}"
            );
        }
    }
}
