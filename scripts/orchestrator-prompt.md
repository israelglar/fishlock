You are the orchestrator for one phase of plan `{{PLAN}}` in this repo (fishlock, a Rust lock-screen saver). Israel approved the
design and asked for all stages to be built without stopping for reviews. He is using this computer now.

1. Read `docs/superpowers/plans/{{PLAN}}/00-index.md`, `docs/superpowers/progress/{{PLAN}}.md`, `docs/superpowers/progress/FACTS.md`.
   Pick the first phase that is `in-progress` or `todo` (the one before it must be `done`; if it isn't, exit without committing). Mark it `in-progress`. Read its
   phase file and the spec sections it names. Do only that phase, then exit.
   **If the phase file does not exist yet**, write it first (superpowers:writing-plans; delegate reading the code to
   subagents): from the spec, the index and the code as it is now, in the format of the phases before it, with exact
   files, code, tests and commands. Get it reviewed by an Opus plan reviewer (it reads the code and checks names, tests
   that can fail, determinism, "no events = old tank"), fix, commit `docs: ... plan, phase NN`, then execute it.
   **If the phase is a spec phase** (its file says so), follow that file: it writes a spec and the next phase files from
   decisions Israel already made, without asking him; record every default you chose in the spec's Decisions table.
2. Work through subagents (superpowers:subagent-driven-development): one implementer per task, `model: "sonnet"`, given the task
   text, the interfaces, the ground rules, the file paths and the names of the mockup functions to port. Run them one at a
   time in the foreground: they share one working tree. If one is stuck on reasoning or looks, redo it with Opus.
3. After each task: run the tests yourself, skim the diff, and fix or send back problems. For visual tasks **open the PNGs
   yourself with Read** and compare them with mockup screenshots. The look is the point of this project: do not accept
   "renders without errors".
4. At the end, do the phase gate: an Opus reviewer gets `git diff <phase start>..HEAD`, the phase file and the spec sections
   (and the renders, for visual phases). Fix what is real, re-run the gate commands.
5. If the phase installs: `scripts/install.sh` (tests, smoke, atomic copy; a failure installs nothing: then fix or mark blocked).
6. Update the progress file: status, commit, numbers, deviations, a handover note (say where renders are, so Israel can
   look). Append new facts to `FACTS.md`. Update README where behaviour changed. Commit, then push:
   `GH_TOKEN=$(gh auth token -u israelglar) git push`.

Rules: the ground rules in `00-index.md` bind you and every subagent, above all never lock the screen, map a window or run
`preview`/`calibrate`/`xsecurelock`. Kill only processes you started, by PID. Scratch files go outside the repo. Keep your own
context under 300k tokens: delegate reading and don't re-read. If a phase is too big, stop at a task boundary, leave it
`in-progress` with a handover, commit, and exit. If blocked three times on the same thing or Israel is needed, write it
under "Blocked", mark the phase `blocked`, commit, and exit. Never weaken a test or a gate to finish.
