use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let component = args.next().ok_or("성분 사전 경로가 필요합니다")?;
    let query = args.next().ok_or("검색식이 필요합니다")?;
    let matcher = kfind::Engine::with_component_resource(std::fs::read(component)?)?
        .compile(&query, Default::default())?;
    for path in args {
        let limits = kfind_documents::Limits {
            input_bytes: 10 << 20,
            decoded_bytes: 32 << 20,
            objects: 10000,
            pages: 100,
            regions: 10000,
            deadline: None,
        };
        let mut data = vec![];
        std::fs::File::open(&path)?
            .take((limits.input_bytes + 1) as u64)
            .read_to_end(&mut data)?;
        let started = std::time::Instant::now();
        match kfind_documents::extract(path, &data, &limits) {
            Err(e) => return Err(format!("{e:?}").into()),
            Ok(document) => {
                let extraction = started.elapsed();
                let searching = std::time::Instant::now();
                let mut hits = 0;
                for r in &document.regions {
                    let progress = r.visit(&matcher, |m| {
                        std::hint::black_box(m);
                        hits += 1;
                        true
                    });
                    if progress.verification != kfind::SearchStatus::Complete
                        || progress.presentation_limited
                    {
                        return Err("검증 미완료".into());
                    }
                }
                println!(
                    "{} {} {} {}",
                    extraction.as_micros(),
                    searching.elapsed().as_micros(),
                    document.regions.len(),
                    hits
                );
            }
        }
    }
    Ok(())
}
