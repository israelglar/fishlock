use fishlock::sim::SEGMENT_STEPS;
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

fn hash_of(fixture: &str, step: &str, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fishlock"))
        .args(["state-hash", "--fixture", fixture, "--seed", "7", "--step", step])
        .args(extra)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// `--no-residents` is the tank of before the residents in another process: the hashes the installed phase-04
/// binary (HEAD 39cba27) printed for seed 7.
#[test]
fn no_residents_is_the_old_tank_in_another_process() {
    for (fixture, step, want) in [
        ("docked", "900", "30a13453905b3b58"),
        ("docked", "30000", "be989dcbbacf6294"),
        ("row3", "900", "d1eafc27e6ee9d29"),
        ("row3", "30000", "1d6adf01b8105c52"),
        ("mobile", "900", "30962c581397b170"),
        ("mobile", "30000", "769bbe78f5a1baaf"),
    ] {
        assert_eq!(hash_of(fixture, step, &["--no-residents"]), want, "{fixture} step {step}");
    }
    // Seed 7 on docked picks a starfish, a cleaner and a ghost: they are in the state.
    assert_ne!(hash_of("docked", "900", &[]), "30a13453905b3b58");
    let forced = hash_of("docked", "900", &["--resident", "seahorses", "--resident", "octopus"]);
    assert_eq!(forced, hash_of("docked", "900", &["--resident", "seahorses", "--resident", "octopus"]));
    assert_ne!(forced, hash_of("docked", "900", &[]));
}

/// A forced kind the scene cannot hold (`tiny` has no wreck, so no ghost) is named on stderr by render-png and
/// state-hash, as by `fishlock residents`; state-hash's stdout stays just the hash. A kind it holds says nothing.
#[test]
fn a_forced_resident_the_scene_cannot_hold_is_named_on_stderr() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_fishlock")).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let line = "residents: this scene cannot hold ghost\n";
    let (stdout, stderr) = run(&["state-hash", "--fixture", "tiny", "--seed", "1", "--step", "0", "--resident", "ghost"]);
    assert_eq!(stderr, line);
    assert!(stdout.len() == 17 && stdout.ends_with('\n') && stdout[..16].chars().all(|c| c.is_ascii_hexdigit()), "{stdout:?}");
    let dir = std::env::temp_dir().join(format!("fishlock-xproc-res-{}", std::process::id()));
    let (_, stderr) = run(&["render-png", "--fixture", "tiny", "--seed", "1", "--secs", "0", "--resident", "ghost", "--out", dir.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(stderr, line);
    let (_, stderr) = run(&["residents", "--fixture", "tiny", "--seed", "1", "--resident", "ghost"]);
    assert_eq!(stderr, line);
    let (_, stderr) = run(&["state-hash", "--fixture", "docked", "--seed", "1", "--step", "0", "--resident", "ghost"]);
    assert_eq!(stderr, "");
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

#[test]
fn moon_spawning_and_eleven_are_the_same_in_two_processes() {
    use fishlock::calendar::{parse_now, LocalClock};
    use fishlock::sim::Sim;
    use fishlock::world::World;

    // the full moon night, and 11:11 falling inside segment 0
    for now in ["2026-11-24T22:00", "2026-06-15T11:10"] {
        let a = hash_with("7", "3000", &["--now", now]);
        assert_eq!(a, hash_with("7", "3000", &["--now", now]), "{now}");
        assert_ne!(a, hash("7", "3000"), "{now}");
    }

    // coral spawning: a seed whose segment 0 has an episode three evenings after the full moon
    let now = "2026-11-27T21:00";
    let (m, c) = fishlock::fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let clock = LocalClock::at(parse_now(now).unwrap());
    let seed = (1..50u64)
        .find(|&s| !Sim::with_clock(world.clone(), s, 3000, clock.clone()).state.scene.events.spawns.is_empty())
        .expect("some seed in 1..50 spawns");
    let seed = seed.to_string();
    let a = hash_with(&seed, "3000", &["--now", now]);
    assert_eq!(a, hash_with(&seed, "3000", &["--now", now]));
    assert_ne!(a, hash(&seed, "3000"));
}

#[test]
fn a_birthday_heart_is_the_same_in_two_processes() {
    use fishlock::calendar::{parse_now, LocalClock, MonthDay};
    use fishlock::sim::Sim;
    use fishlock::world::World;
    let path = std::env::temp_dir().join(format!("fishlock-xproc-dates-{}.toml", std::process::id()));
    std::fs::write(&path, "[[birthday]]\ndate = \"03-14\"\n").unwrap();
    let now = "2026-03-14T12:00";
    let (m, c) = fishlock::fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let clock = LocalClock::at(parse_now(now).unwrap()).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
    // a seed and a step inside its hold
    let (seed, step) = (1..30u64)
        .find_map(|s| {
            let w = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart?;
            let step = w.start_step + 200;
            Sim::with_clock(world.clone(), s, step, clock.clone()).state.heart.is_some().then_some((s, step))
        })
        .expect("a heart in seeds 1..30");
    let (seed, step, p) = (seed.to_string(), step.to_string(), path.to_str().unwrap().to_string());
    let p = p.as_str();
    let a = hash_with(&seed, &step, &["--now", now, "--dates", p]);
    assert_eq!(a, hash_with(&seed, &step, &["--now", now, "--dates", p]));
    assert_ne!(a, hash_with(&seed, &step, &["--now", now]));
    // without the dates file it is an ordinary day
    assert_eq!(hash_with(&seed, &step, &["--now", now]), hash(&seed, &step));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_cleaning_and_baby_fish_are_the_same_in_two_processes() {
    use fishlock::calendar::LocalClock;
    use fishlock::sim::{Mode, Picks, ResidentKind, Sim, STEP_HZ};
    use fishlock::world::World;
    let (m, c) = fishlock::fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let picks = Picks { mode: Mode::On, force: vec![ResidentKind::Cleaner, ResidentKind::Baby] };
    // a seed with both and a step inside its first hold
    let (seed, step) = (1..30u64)
        .find_map(|s| {
            let mut sim = Sim::with_residents(world.clone(), s, 0, LocalClock::none(), picks.clone());
            sim.state.babies.as_ref()?;
            let arrived = (1..SEGMENT_STEPS / STEP_HZ).find_map(|k| {
                sim.advance_to(k * STEP_HZ);
                sim.state.cleaning.as_ref().and_then(|r| r.arrived)
            })?;
            Some((s, arrived + 6 * STEP_HZ))
        })
        .expect("a hold and babies in seeds 1..30");
    let (seed, step) = (seed.to_string(), step.to_string());
    let forced = ["--resident", "cleaner", "--resident", "baby"];
    let a = hash_with(&seed, &step, &forced);
    assert_eq!(a, hash_with(&seed, &step, &forced));
    assert_ne!(a, hash_with(&seed, &step, &["--no-residents"]));
}

#[test]
fn rare_visitors_are_the_same_in_two_processes() {
    use fishlock::sim::{Sim, VisitorKind};
    use fishlock::world::World;
    let (m, c) = fishlock::fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    for (seed, kind) in [(17u64, VisitorKind::Manta), (12, VisitorKind::Swordfish), (11, VisitorKind::Bottle), (16, VisitorKind::Boat), (0, VisitorKind::Dolphins), (85, VisitorKind::Shark), (69, VisitorKind::Shark), (24, VisitorKind::Diver)] {
        let sim = Sim::new(world.clone(), seed, 0);
        let visit = sim.state.scene.visits.iter().find(|v| v.kind == kind).unwrap_or_else(|| panic!("seed {seed} holds no {kind:?}"));
        // Half a second in, when the swordfish is still crossing; 20 s for the shark, when the schools have reacted.
        let into = if kind == VisitorKind::Shark { 600 } else { 15 };
        let (seed, step) = (seed.to_string(), (visit.start_step + into).to_string());
        assert_eq!(hash(&seed, &step), hash(&seed, &step), "{kind:?}");
    }
}
