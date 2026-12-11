pub fn product_stderr(stderr: &[u8]) -> Vec<u8> {
    stderr
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !cfg!(feature = "structured-profile") || !is_profile_counter(line))
        .flatten()
        .copied()
        .collect()
}

fn is_profile_counter(line: &[u8]) -> bool {
    let Ok(line) = std::str::from_utf8(line) else {
        return false;
    };
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    matches!(
        fields.as_slice(),
        ["counter", label, calls, bytes]
            if line.starts_with("counter ")
                && label.bytes().all(|byte| byte.is_ascii_alphabetic())
                && calls.parse::<u64>().is_ok()
                && bytes.parse::<u64>().is_ok()
    )
}
