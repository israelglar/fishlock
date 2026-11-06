use std::process::Command;

fn hash(seed: &str, step: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fishlock"))
        .args(["state-hash", "--fixture", "docked", "--seed", seed, "--step", step])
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
