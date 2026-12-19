use std::process::Command;

fn hash(seed: &str, step: &str) -> String {
    hash_with(seed, step, &[])
}

fn hash_with(seed: &str, step: &str, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fishlock"))
        .args(["state-hash", "--fixture", "docked", "--seed", seed, "--step", step])
        .args(extra)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn two_processes_compute_the_same_state() {
    let a = hash("11", "60000"); // past the first segment boundary
    let b = hash("11", "60000");
    assert_eq!(a, b);
    assert_eq!(a.trim().len(), 16);
    assert_ne!(a, hash("12", "60000"));
}

#[test]
fn now_changes_the_state_only_on_a_calendar_day() {
    let plain = hash("7", "3000");
    let advent = hash_with("7", "3000", &["--now", "2026-12-19T12:00"]);
    assert_eq!(advent, hash_with("7", "3000", &["--now", "2026-12-19T12:00"]));
    assert_ne!(advent, plain);
    assert_eq!(hash_with("7", "3000", &["--now", "2026-06-15T12:00"]), plain);
}

#[test]
fn new_year_fireworks_are_the_same_in_two_processes() {
    let a = hash_with("7", "3000", &["--now", "2027-01-01T00:02"]);
    assert_eq!(a, hash_with("7", "3000", &["--now", "2027-01-01T00:02"]));
    assert_ne!(a, hash("7", "3000"));
}
