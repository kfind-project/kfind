use std::{
    env,
    path::{Path, PathBuf},
};
pub const FULL_POS_FILE: &str = "lexicon.bin";
#[must_use]
pub fn auto_full_pos_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(directory) = env::var_os("KFIND_DATA_DIR") {
        push_candidate(
            &mut candidates,
            PathBuf::from(directory).join(FULL_POS_FILE),
        );
    }
    if let Ok(executable) = env::current_exe()
        && let Some(prefix) = executable.parent().and_then(Path::parent)
    {
        push_candidate(
            &mut candidates,
            prefix.join("share/kfind").join(FULL_POS_FILE),
        );
    }
    if let Some(directory) = env::var_os("XDG_DATA_HOME") {
        push_candidate(
            &mut candidates,
            PathBuf::from(directory).join("kfind").join(FULL_POS_FILE),
        );
    } else if let Some(home) = env::var_os("HOME") {
        push_candidate(
            &mut candidates,
            PathBuf::from(home)
                .join(".local/share/kfind")
                .join(FULL_POS_FILE),
        );
    }
    for path in [
        PathBuf::from("data/generated/full-pos").join(FULL_POS_FILE),
        PathBuf::from("data/generated").join(FULL_POS_FILE),
        PathBuf::from("/opt/homebrew/share/kfind").join(FULL_POS_FILE),
        PathBuf::from("/usr/local/share/kfind").join(FULL_POS_FILE),
    ] {
        push_candidate(&mut candidates, path);
    }
    candidates
}

#[must_use]
pub fn auto_data_candidates(file: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(executable) = env::current_exe()
        && let Some(prefix) = executable.parent().and_then(Path::parent)
    {
        push_candidate(&mut candidates, prefix.join("share/kfind").join(file));
    }
    if let Some(directory) = env::var_os("XDG_DATA_HOME") {
        push_candidate(
            &mut candidates,
            PathBuf::from(directory).join("kfind").join(file),
        );
    } else if let Some(home) = env::var_os("HOME") {
        push_candidate(
            &mut candidates,
            PathBuf::from(home).join(".local/share/kfind").join(file),
        );
    }
    for path in [
        PathBuf::from("data/generated/component").join(file),
        PathBuf::from("data/generated").join(file),
        PathBuf::from("/opt/homebrew/share/kfind").join(file),
        PathBuf::from("/usr/local/share/kfind").join(file),
    ] {
        push_candidate(&mut candidates, path);
    }
    candidates
}

pub fn push_candidate(candidates: &mut Vec<PathBuf>, path: PathBuf) {
    if !candidates.contains(&path) {
        candidates.push(path);
    }
}
