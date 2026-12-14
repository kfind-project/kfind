use kfind::expert::MatcherExt;
use kfind::{Engine, InputScope, SearchMode, SearchQueryOptions, SourceOptions};
use std::{collections::HashSet, hint::black_box, time::Instant};
fn main() {
    let data = std::fs::read("target/component-resource/morphology-component-compact.kfc").unwrap();
    let start = Instant::now();
    let engine = Engine::with_component_resource(data).unwrap();
    let init = start.elapsed().as_micros();
    let mut tasks = Vec::new();
    let mut programs = 0;
    let mut anchors = 0;
    let mut compilation = 0;
    for (q, t) in [
        ("j:로", "학교로 집으로 길로 집로 서울로 A로 ‘길’로 길로"),
        ("j:는", "나는 걷는 사람은 학교는 책는 서울은"),
        ("j:을", "책을 학교를 걸을 길을 책를"),
        (
            "학교",
            "학교든지 학교란 학교치고는 학교에다가는 학교로 학교을",
        ),
        ("책", "책이든 책이란 책이든지 책으로도 책을 책는"),
        ("길", "길로 길이든 길이란 길을 따라 걸었다."),
        ("걷다", "길을 걸어 보고 걷는 사람과 걸으셨느냐고 물었다."),
        ("살다", "서울에서 사는 사람은 오래 살고 싶다."),
        ("이다", "학교이다 학생이었다 학교란 무엇인가"),
        ("학교", "**학교**로 학교는 학교가 학교에다가"),
        ("먹다", "먹어 보았다. 먹고 싶다. 먹을 때 먹기가 어렵다."),
    ] {
        for (mode, fuzzy, precise) in [
            (SearchMode::Smart, false, false),
            (SearchMode::Smart, true, false),
            (SearchMode::Smart, false, true),
            (SearchMode::Exact, false, false),
            (SearchMode::Broad, false, false),
        ] {
            let start = Instant::now();
            let matcher = engine
                .compile(
                    q,
                    SearchQueryOptions {
                        mode,
                        fuzzy,
                        precise,
                        ..Default::default()
                    },
                )
                .unwrap();
            compilation += start.elapsed().as_nanos();
            let p = matcher.plan().atoms.iter().flat_map(|a| &a.programs);
            programs += p.clone().count();
            anchors += p.map(|b| &b.anchor).collect::<HashSet<_>>().len();
            let opts = SourceOptions {
                scope: if t.contains('*') {
                    InputScope::Text
                } else {
                    InputScope::Raw
                },
                details: true,
                extension: "md",
                ..Default::default()
            };
            tasks.push((matcher, t, opts));
        }
    }
    if std::env::args().len() > 1 {
        for (i, (m, t, o)) in tasks.iter().enumerate() {
            println!("{i} {:?}", m.search(t, *o));
        }
        return;
    }
    let mut ns = vec![];
    let start = Instant::now();
    for (m, t, o) in &tasks {
        let a = Instant::now();
        for _ in 0..300 {
            black_box(m.search(black_box(t), *o));
        }
        ns.push(a.elapsed().as_nanos() / 300);
    }
    let rate = (tasks.len() * 300) as f64 / start.elapsed().as_secs_f64();
    ns.sort();
    println!(
        "{init} {compilation} {programs} {anchors} {rate:.0} {}",
        ns[ns.len() * 95 / 100]
    );
}
