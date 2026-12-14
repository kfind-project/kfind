use kfind_morph::ParticleVerifier;
use std::{hint::black_box, time::Instant};
fn main() {
    let now = Instant::now();
    let v = ParticleVerifier::default();
    let init = now.elapsed().as_micros();
    let forms = [
        "이",
        "가",
        "을",
        "를",
        "은",
        "는",
        "과",
        "와",
        "아",
        "야",
        "이면",
        "면",
        "으로",
        "로",
        "으로서",
        "로서",
        "으로써",
        "로써",
        "에게",
        "한테",
        "께",
        "에",
        "에다가",
        "에다",
        "에서",
        "서",
        "에게서",
        "한테서",
        "부터",
        "의",
        "도",
        "만",
        "까지",
        "조차",
        "마저",
        "께서",
        "같이",
        "대로",
        "더러",
        "마다",
        "만큼",
        "밖에",
        "보고",
        "보다",
        "뿐",
        "처럼",
        "치고",
        "커녕",
        "이나",
        "나",
        "이든",
        "든",
        "이든지",
        "든지",
        "이나마",
        "나마",
        "이라도",
        "라도",
        "이란",
        "란",
        "이야말로",
        "야말로",
        "이랑",
        "랑",
        "하고",
    ];
    let items = ["학교", "길", "책"].map(|h| forms.iter().map(|&f| (h, f)).collect::<Vec<_>>());
    let mut ns = Vec::new();
    let now = Instant::now();
    for (h, t) in items.iter().flatten() {
        let start = Instant::now();
        for _ in 0..10000 {
            black_box(v.verify_prefix(black_box(h), black_box(t)));
        }
        ns.push(start.elapsed().as_nanos() / 10000);
    }
    let rate = ns.len() as f64 * 10000. / now.elapsed().as_secs_f64();
    ns.sort();
    println!("{init} {rate:.0} {} {}", ns[ns.len() * 95 / 100], ns.len());
}
