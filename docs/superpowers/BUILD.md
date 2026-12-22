# Rules for every agent that builds fishlock

Rust saver for a lock screen: one pixel-art aquarium across all monitors. The look is the point of the project. Israel is using this
computer while you work.

- **No spoilers:** Israel wants to be surprised by the tank. The `summary` of a closing agent never names a creature, event or behaviour: say that it works, and
  what needs him. Details belong in the handover.
- **Never take the screen:** free to run are `cargo build|test`, `render-png`, `state-hash`, `monitors`, `residents` and `smoke`. Never run `fishlock
  preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, `xset dpms`, or map a window. Kill only processes you started, by PID.
- **Never touch the live lock:** `~/.config/i3`, `~/.local/bin/fishlock-lock`, `~/.config/fishlock/*`, xss-lock, `~/.cargo/bin/fishlock*`. Never
  run `scripts/install.sh`.
- **Determinism** (`world`, `layout`, `terrain`, `sim/**`, `calendar/**`): every saver process must compute the same tank. No `HashMap`/`HashSet`,
  threads, clock reads, env reads or `rand`; randomness only from `crate::rng::Rng` with its own `*_LANE` constant (a test finds
  duplicates); new sim state goes into `State::hash`. Only `daylight.rs` reads the clock or `FISHLOCK_NOW`.
- **No panics and no unbounded loops** in anything the saver runs.
- **Cost:** a screen may redraw at most 8% of its pixels on average (14% on the laptop). Never raise a limit or pick other seeds to pass.
  The engine installs on Israel's live lock screen after each phase.
- **Drawing:** match the tank's style: whole art pixels, few tones, colours from the module's palette. Render with `render-png`, open
  the PNGs with Read, and improve until it reads as the creature at a glance. Two or three rounds are normal; stop when it does. Put
  renders in `~/.cache/fishlock-renders/`, never in the repo.
- **Snapshots:** bless (`UPDATE_SNAPSHOTS=1 cargo test --test snapshot`) only when pixels change on purpose, after opening the renders.
- **Tests** sit in the same file or folder as the code. `cargo test --lib <module>` takes about 10 s; the whole suite over a minute.
- Known traps: README "Known landmines"; measured facts: `docs/superpowers/progress/FACTS.md`.
