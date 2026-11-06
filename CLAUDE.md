@~/projects/CLAUDE.md

# fishlock — animated multi-monitor fish-tank lock screen

Local-only project (no remote yet). Rust saver for xsecurelock that renders one
continuous aquarium across all monitors. Design:
`docs/superpowers/specs/2026-11-06-fishlock-design.md`.

- Free to run anytime (user keeps working): `cargo test`, offscreen renders,
  offscreen benchmarks.
- Needs the user's explicit go-ahead: anything that locks the screen or takes
  over the displays (lock runs, `fishlock preview`/`calibrate`, on-display
  DisplayLink benchmark).
- Do not change the live lock path (i3 `$mod+Escape`, xss-lock) until the
  manual lock checklist in the spec passes.
