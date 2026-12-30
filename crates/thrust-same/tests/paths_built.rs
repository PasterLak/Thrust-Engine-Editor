#![allow(clippy::unwrap_used)]

mod paths;

use paths::{check, scene};
use std::path::Path;
use thrust_stage::trial::Trial;

#[test]
fn built_blocks_reach_their_own_values_by_path() {
    let root = Path::new(env!("SAME_PROJECT"));
    let saves = std::env::temp_dir().join(format!("thrust-paths-{}", std::process::id()));
    let mut trial = Trial::built(&thrust_same::PROJECT, root, &saves, &scene()).unwrap();
    check(&trial.step().unwrap());
    drop(trial);
    let _ = std::fs::remove_dir_all(saves);
}
