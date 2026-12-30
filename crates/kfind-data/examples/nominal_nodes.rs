//! 한글 표제어의 실제 성분 정렬과 명사 노드를 생성 도구에 전달한다.
use kfind_data::{COMPONENT_RESOURCE_SOURCE_DIGEST, decode_component_resource};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args_os().nth(1).ok_or("성분 사전 경로 누락")?;
    let resource = decode_component_resource(
        "nominal_nodes",
        std::fs::read(file)?,
        &COMPONENT_RESOURCE_SOURCE_DIGEST,
    )?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let word = line?;
        if word.is_empty() || !word.chars().all(|c| ('가'..='힣').contains(&c)) {
            return Err("한글 표제어가 필요합니다".into());
        }
        let mut declared = false;
        let mut nodes = Vec::new();
        for (start, _) in word.char_indices() {
            resource.common_prefix_analysis_refs(&word.as_bytes()[start..], |size, entry| {
                let end = start + size;
                declared |= start == 0 && end == word.len() && entry.components().len() != 0;
                if entry.positions().iter().any(|p| p.is_nominal()) {
                    nodes.push((start / 3, end / 3, entry.pos()));
                }
            });
        }
        write!(out, "{word}\t{}", u8::from(declared))?;
        for (start, end, pos) in nodes {
            write!(out, "\t{start}:{end}:{pos}")?;
        }
        writeln!(out)?;
    }
    Ok(())
}
