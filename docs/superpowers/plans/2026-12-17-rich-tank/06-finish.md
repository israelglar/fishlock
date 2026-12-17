# Phase 06 — Finish

- [ ] **Whole-branch review** (Opus, `git diff 730a252..HEAD -- src tests scripts`, the spec): correctness, panics and
  unbounded loops in saver code, determinism, leftovers (`sprites.rs`, dead damage code, unused functions), duplicated
  helpers. Fix what is real; record what is declined and why.
- [ ] **Long run:** `fishlock smoke --secs 300`: no early exit, RSS stable (print RSS at start and end), CPU recorded.
- [ ] **README.md** (new, short, English): what it is, setups and automatic layout, optional `[[layout]]` profiles with
  `fishlock monitors`, commands, install and rollback, test commands, "Known landmines" with the measured ones.
- [ ] **CLAUDE.md:** link the new spec and plan, `smoke` is free to run, `scripts/install.sh` is the way to install.
- [ ] **docs/manual-checklist.md:** new section "Rich tank: needs Israel" with exact commands: lock and look on each setup,
  plug/unplug while locked, wrong password then Escape (prompt area repaints), blank and wake, `DisplayLinkManager` CPU
  with `top` before/after, save a profile if side-by-side bottoms don't line up.
- [ ] `scripts/install.sh`, final commit, progress file complete with the numbers.
