use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::path::PathBuf;

use super::{OrderedSource, SearchIssue};
use crate::SearchIssueKind;

const LIST_BYTES: usize = 16 * 1024 * 1024;
const FAN_IN: usize = 16;

#[derive(Default)]
pub(super) struct Sources {
    batch: Vec<OrderedSource>,
    payload: usize,
    levels: Vec<Vec<Run>>,
}

impl Sources {
    pub(super) fn push(&mut self, source: OrderedSource) -> io::Result<()> {
        let bytes = match &source {
            OrderedSource::File(path) => path.capacity(),
            OrderedSource::Stdin => 0,
            OrderedSource::Issue(issue) => {
                issue.message.capacity() + issue.path.as_ref().map_or(0, PathBuf::capacity)
            }
        };
        let slots = if self.batch.len() == self.batch.capacity() {
            self.batch.capacity().max(2) * 2
        } else {
            self.batch.capacity()
        };
        if !self.batch.is_empty()
            && self.payload + bytes + slots * size_of::<OrderedSource>() > LIST_BYTES
        {
            self.flush()?;
        }
        self.payload += bytes;
        self.batch.push(source);
        Ok(())
    }

    fn sort(&mut self) {
        self.batch.sort_by(|a, b| a.path().cmp(&b.path()));
    }

    fn flush(&mut self) -> io::Result<()> {
        self.sort();
        let mut run = Run::write(self.batch.drain(..).map(Ok))?;
        self.payload = 0;
        for level in &mut self.levels {
            level.push(run);
            if level.len() < FAN_IN {
                return Ok(());
            }
            run = Run::write(Merge(std::mem::take(level)))?;
        }
        self.levels.push(vec![run]);
        Ok(())
    }

    pub(super) fn finish(
        mut self,
    ) -> io::Result<Box<dyn Iterator<Item = io::Result<OrderedSource>>>> {
        if self.levels.is_empty() {
            self.sort();
            return Ok(Box::new(self.batch.into_iter().map(Ok)));
        }
        if !self.batch.is_empty() {
            self.flush()?;
        }
        // Earlier runs win ties, just as in the stable in-memory sort.
        Ok(Box::new(Merge(
            self.levels.into_iter().rev().flatten().collect(),
        )))
    }
}

struct Merge(Vec<Run>);
impl Iterator for Merge {
    type Item = io::Result<OrderedSource>;
    fn next(&mut self) -> Option<Self::Item> {
        let mut best = None;
        for (i, run) in self.0.iter_mut().enumerate() {
            if run.head.is_none() && run.remaining > 0 {
                match read_source(&mut run.reader) {
                    Ok(source) => run.head = Some(source),
                    Err(error) => return Some(Err(error)),
                }
                run.remaining -= 1;
            }
            if let Some(source) = &run.head
                && best.is_none_or(|(_, path)| source.path() < path)
            {
                best = Some((i, source.path()));
            }
        }
        let (i, _) = best?;
        self.0[i].head.take().map(Ok)
    }
}

struct Run {
    reader: BufReader<File>,
    remaining: usize,
    head: Option<OrderedSource>,
}
impl Run {
    fn write(items: impl Iterator<Item = io::Result<OrderedSource>>) -> io::Result<Self> {
        let mut writer = BufWriter::new(tempfile::tempfile()?);
        let mut remaining = 0;
        for item in items {
            write_source(&mut writer, &item?)?;
            remaining += 1;
        }
        writer.flush()?;
        let mut file = writer.into_inner().map_err(|error| error.into_error())?;
        file.rewind()?;
        Ok(Self {
            reader: BufReader::new(file),
            remaining,
            head: None,
        })
    }
}

// A private run is consumed by this process only. Length prefixes preserve
// embedded separators and line breaks in both paths and diagnostics.
fn write_bytes(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    out.write_all(&bytes.len().to_ne_bytes())?;
    out.write_all(bytes)
}

fn read_bytes(input: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0; size_of::<usize>()];
    input.read_exact(&mut len)?;
    let mut bytes = vec![0; usize::from_ne_bytes(len)];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(unix)]
fn write_path(out: &mut impl Write, path: &std::path::Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    write_bytes(out, path.as_os_str().as_bytes())
}

#[cfg(unix)]
fn read_path(input: &mut impl Read) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    Ok(std::ffi::OsString::from_vec(read_bytes(input)?).into())
}

#[cfg(windows)]
fn write_path(out: &mut impl Write, path: &std::path::Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let bytes = path
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_ne_bytes)
        .collect::<Vec<_>>();
    write_bytes(out, &bytes)
}

#[cfg(windows)]
fn read_path(input: &mut impl Read) -> io::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let bytes = read_bytes(input)?;
    let wide = bytes.as_chunks::<2>();
    if !wide.1.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let units = wide
        .0
        .iter()
        .copied()
        .map(u16::from_ne_bytes)
        .collect::<Vec<_>>();
    Ok(std::ffi::OsString::from_wide(&units).into())
}

fn write_source(out: &mut impl Write, source: &OrderedSource) -> io::Result<()> {
    match source {
        OrderedSource::Stdin => out.write_all(&[0]),
        OrderedSource::File(path) => {
            out.write_all(&[1])?;
            write_path(out, path)
        }
        OrderedSource::Issue(issue) => {
            let tag = match issue.kind {
                SearchIssueKind::Walk => 2,
                SearchIssueKind::Input => 3,
                SearchIssueKind::WorkerPanic => 4,
            };
            out.write_all(&[tag, u8::from(issue.path.is_some())])?;
            if let Some(path) = &issue.path {
                write_path(out, path)?;
            }
            write_bytes(out, issue.message.as_bytes())
        }
    }
}

fn read_source(input: &mut impl Read) -> io::Result<OrderedSource> {
    let mut tag = [0];
    input.read_exact(&mut tag)?;
    let kind = match tag[0] {
        0 => return Ok(OrderedSource::Stdin),
        1 => return read_path(input).map(OrderedSource::File),
        2 => SearchIssueKind::Walk,
        3 => SearchIssueKind::Input,
        4 => SearchIssueKind::WorkerPanic,
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    input.read_exact(&mut tag)?;
    let path = (tag[0] != 0).then(|| read_path(input)).transpose()?;
    let message = String::from_utf8(read_bytes(input)?).map_err(io::Error::other)?;
    Ok(OrderedSource::Issue(SearchIssue {
        kind,
        path,
        message,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_runs_preserve_stable_path_order() -> io::Result<()> {
        #[cfg(unix)]
        let raw = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![255, 10])
        };
        #[cfg(windows)]
        let raw = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[0xd800, 10])
        };
        let entries = |i: usize| {
            [
                OrderedSource::File(raw.clone().into()),
                OrderedSource::Issue(SearchIssue {
                    kind: SearchIssueKind::Walk,
                    path: Some("-".into()),
                    message: format!("error\n{i}"),
                }),
                OrderedSource::File("-".into()),
                OrderedSource::Issue(SearchIssue {
                    kind: SearchIssueKind::WorkerPanic,
                    path: None,
                    message: i.to_string(),
                }),
                OrderedSource::Stdin,
            ]
        };
        let mut sources = Sources::default();
        let mut expected = Vec::new();
        for i in 0..FAN_IN + 2 {
            expected.extend(entries(i));
            for item in entries(i) {
                sources.push(item)?;
            }
            sources.flush()?;
        }
        expected.sort_by(|a, b| a.path().cmp(&b.path()));
        assert_eq!(sources.finish()?.collect::<io::Result<Vec<_>>>()?, expected);
        Ok(())
    }

    #[test]
    fn truncated_run_reports_read_error() -> io::Result<()> {
        let run = Run::write(std::iter::once(Ok(OrderedSource::File("path".into()))))?;
        run.reader.get_ref().set_len(1)?;
        assert_eq!(
            Merge(vec![run]).next().unwrap().unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        Ok(())
    }
}
