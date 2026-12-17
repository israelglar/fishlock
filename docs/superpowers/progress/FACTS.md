# Facts (append-only, one bullet each)

- v1 baseline 2026-12-17: one segment (54,000 steps, 12 fish) fast-forwards in 0.047 s docked, 0.010 s mobile, process start
  included. `render-png --fixture docked` takes 0.11 s.
- v1 has about 3,300 lines in `src` + `tests`. `cargo test` is slow in debug because of per-pixel render tests (about a minute).
- Live X right now: Samsung 3440×1440 (`SAM-0F1E-43575354`, 797×333 mm) at 0,0 and laptop (`CSO-1615-00000000`, 344×215 mm) at
  3440,0. `~/.config/fishlock/layout.toml` describes only the docked desk (two `DUS-2700-00000001` + laptop below).
- Art pixels: 6 device px on the externals and the wide screen (1.40 / 1.39 mm), 11 on the laptop (1.48 mm).
- Mockup screenshots: in a scratch folder outside the repo, `npm i playwright-core`, launch
  `chromium` with `executablePath: '/usr/bin/google-chrome', headless: true`, open the mockup file, then in the page:
  `mock.pause(); mock.setHour(23); mock.setView('all'|'left'|'right'|'laptop'); mock.whale(t); mock.turtle(t); mock.step(n)`
  and screenshot `#c`. The mockup's functions are top-level, so `page.evaluate` can also call `h2`, `n1`, … for test values.
- Mockup damage with 4×4 tiles: externals 5.0–5.2% average, laptop 8.4–9.1% (noon / night), worst frame 22%.
- No Xvfb here, and Xephyr would open a window on Israel's desktop: don't. Use `fishlock smoke` (unmapped windows).
- The saver must full-redraw after Expose/Map: picom drops the area under the password box.
- xsecurelock restarts every saver on wake and on monitor changes, so start-up time (fast-forward + backdrop) is what the
  user sees as black.
- The live setup (wide + laptop) uses automatic placement: wide at (0, 0), laptop at (813, 118) mm. `layout.toml`'s `default`
  profile is refused there with `no monitor for DUS-2700-00000001 #0`, which is correct.
- According to the X server source, RandR monitors report the output's mm size unrotated for rotated screens. Read in the
  source, not tested on a rotated screen; `layout::sane_size` handles both cases.
- xsecurelock can be running while a phase works (Israel's screen was locked overnight). `smoke` and `install.sh` are fine then.
- `pgrep -f fishlock` also matches xss-lock, the locker wrapper and the orchestrator itself: never `pkill` by that name.
