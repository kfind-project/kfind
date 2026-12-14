use kfind_documents::{Document, Error, Limits, extract};
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    num::NonZeroUsize,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Instant,
};

pub(super) fn limits() -> Limits {
    Limits {
        input_bytes: 64 << 20,
        decoded_bytes: 128 << 20,
        objects: 1_000_000,
        pages: 10_000,
        regions: 100_000,
        deadline: None,
    }
}

pub(super) fn child() -> io::Result<()> {
    let limits = limits();
    let mut data = Vec::new();
    io::stdin()
        .lock()
        .take(limits.input_bytes as u64 + 1)
        .read_to_end(&mut data)?;
    let response = extract(String::new(), &data, &limits);
    let mut output = io::BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut output, &response)?;
    output.flush()
}

pub(super) fn parse(
    mut file: File,
    id: &str,
    limits: &Limits,
    maximum: Option<NonZeroUsize>,
) -> io::Result<Result<Document, Error>> {
    file.rewind()?;
    let cap = maximum.map_or(limits.decoded_bytes, NonZeroUsize::get);
    let mut process = Command::new(std::env::current_exe()?)
        .arg("--extract-stdin")
        .stdin(file)
        .stdout(Stdio::piped())
        .spawn()?;
    let pipe = process.stdout.take().expect("piped stdout");
    let (sender, receiver) = mpsc::channel();
    let reader = thread::Builder::new().spawn(move || {
        let mut data = Vec::new();
        let result = pipe
            .take((cap as u64).saturating_add(1))
            .read_to_end(&mut data)
            .map(|_| data);
        let _ = sender.send(result);
    });
    let received = if reader.is_err() {
        None
    } else if let Some(end) = limits.deadline {
        end.checked_duration_since(Instant::now())
            .and_then(|remaining| receiver.recv_timeout(remaining).ok())
    } else {
        receiver.recv().ok()
    };
    let exceeded = !matches!(&received,Some(Ok(bytes)) if bytes.len()<=cap)
        || limits.deadline.is_some_and(|end| Instant::now() >= end);
    let killed = exceeded.then(|| process.kill());
    let status = process.wait()?;
    reader?
        .join()
        .map_err(|_| io::Error::other("추출 응답 읽기 실패"))?;
    if let Some(Err(error)) = killed
        && error.kind() != io::ErrorKind::InvalidInput
    {
        return Err(error);
    }
    let Some(bytes) = received else {
        return Ok(Err(Error::Limit));
    };
    let bytes = bytes?;
    if exceeded {
        return Ok(Err(Error::Limit));
    }
    if !status.success() {
        return Err(io::Error::other(format!("문서 파서 종료 {status}")));
    }
    let mut result: Result<Document, Error> = serde_json::from_slice(&bytes)?;
    if let Ok(doc) = &mut result {
        doc.id = id.to_owned();
    }
    Ok(result)
}
