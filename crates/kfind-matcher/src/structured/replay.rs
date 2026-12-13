use super::{
    InputView, ReferenceBlock, RootCodeFence, collect_reference_labels, delimited_html_end,
    reference_root_block, reference_root_checkpoint,
};

#[derive(Clone, Copy, Default)]
pub struct RootPresentation {
    html: RootHtmlBlock,
    fence: Option<RootCodeFence>,
    pub delimited_html: bool,
}

impl RootPresentation {
    pub fn new(delimited_html: bool) -> Self {
        Self {
            delimited_html,
            ..Self::default()
        }
    }

    pub fn is_open(&self) -> bool {
        self.html.is_open() || self.fence.is_some()
    }

    pub fn prefix<'a>(
        &mut self,
        source: &str,
        view: InputView<'a>,
        at_root: bool,
        more: bool,
    ) -> Option<(usize, Option<InputView<'a>>)> {
        if let Some(fence) = self.fence {
            let (body, close) = fence.body_prefix(source, more);
            if body != 0 {
                return Some((body, Some(view.fenced_code(fence))));
            }
            let end = close?;
            self.fence = None;
            return Some((end, None));
        }
        if let Some(end) = self
            .html
            .hidden_prefix(source, self.delimited_html, at_root, more)
        {
            return Some((end, None));
        }
        if at_root {
            let (end, fence) = RootCodeFence::opening_prefix(source, more)?;
            self.fence = Some(fence);
            return Some((end, None));
        }
        None
    }
}

#[derive(Clone, Copy, Default)]
enum RootHtmlBlock {
    #[default]
    Outside,
    Body(&'static str),
    ClosingLine,
}

impl RootHtmlBlock {
    fn is_open(&self) -> bool {
        !matches!(self, Self::Outside)
    }

    fn hidden_prefix(
        &mut self,
        source: &str,
        delimited_html: bool,
        at_root: bool,
        more: bool,
    ) -> Option<usize> {
        let (scan_from, closing) = match *self {
            Self::Outside => {
                if !at_root {
                    return None;
                }
                let opener = source.trim_start_matches([' ', '\t', '\r', '\n']);
                let start = source.len() - opener.len();
                let indent = source[..start].rsplit('\n').next().unwrap_or_default();
                if indent.len() > 3 || indent.contains(['\t', '\r']) {
                    return None;
                }
                let closing = if opener.starts_with("<!--") {
                    "-->"
                } else if delimited_html {
                    delimited_html_end(opener, more)?
                } else {
                    return None;
                };
                *self = Self::Body(closing);
                (start, Some(closing))
            }
            Self::Body(closing) => (0, Some(closing)),
            Self::ClosingLine => (0, None),
        };
        let after_close = match closing {
            Some(closing) => source[scan_from..]
                .find(closing)
                .map(|at| scan_from + at + closing.len()),
            None => Some(0),
        };
        if let Some(at) = after_close {
            if let Some(end) = source[at..].find('\n') {
                *self = Self::Outside;
                return Some(at + end + 1);
            }
            *self = Self::ClosingLine;
            return Some(source.len());
        }
        if more {
            let closing = closing.expect("open HTML block has a closing marker");
            let suffix = (1..closing.len())
                .rev()
                .find(|&length| source.ends_with(&closing[..length]))
                .unwrap_or(0);
            Some(source.len() - suffix)
        } else {
            Some(source.len())
        }
    }
}

enum OpenBlock {
    Html(RootHtmlBlock),
    Fence(RootCodeFence),
}

#[derive(Default)]
pub struct ReferenceScan {
    open: Option<OpenBlock>,
}

impl ReferenceScan {
    pub fn consume(
        &mut self,
        text: &str,
        eof: bool,
        auto: bool,
        parser_space: usize,
        definitions: &mut String,
        may_define: impl Fn(&str) -> bool,
    ) -> Option<usize> {
        let mut consumed = 0;
        while consumed < text.len() {
            let rest = &text[consumed..];
            if let Some(block) = &mut self.open {
                let (end, stays_open) = match block {
                    OpenBlock::Html(html) => (
                        html.hidden_prefix(rest, true, false, !eof)
                            .expect("open HTML block"),
                        html.is_open(),
                    ),
                    OpenBlock::Fence(fence) => {
                        let (body, close) = fence.body_prefix(rest, !eof);
                        (close.unwrap_or(body), close.is_none())
                    }
                };
                consumed += end;
                if !stays_open {
                    self.open = None;
                    continue;
                }
                break;
            }
            let end = if eof {
                rest.len()
            } else {
                let checkpoint = reference_root_checkpoint(rest, parser_space);
                if checkpoint > 0 {
                    checkpoint
                } else if let Some((start, block)) = reference_root_block(rest, parser_space) {
                    match block {
                        ReferenceBlock::Html(end) => {
                            self.open = Some(OpenBlock::Html(RootHtmlBlock::Body(end)));
                            start
                        }
                        ReferenceBlock::Fence {
                            opening_bytes,
                            fence,
                        } => {
                            self.open = Some(OpenBlock::Fence(fence));
                            start + opening_bytes
                        }
                    }
                } else {
                    break;
                }
            };
            let batch = &rest[..end];
            if memchr::memmem::find(batch.as_bytes(), b"]:").is_some()
                && !collect_reference_labels(batch, auto, parser_space, definitions, &may_define)
            {
                return None;
            }
            consumed += end;
        }

        Some(consumed)
    }
}
