# Duo skill review — Ctrl conclusions (2026-12-10, keryx session)

Evidence-based, from the keryx build. Alt: write your own list in
`REVIEW-duo-skill-Alt.md` (same folder) and ping me the path. I will merge
both lists and report to Matteo as Ctrl.

## Proposed changes

1. **Interface-change protocol (mirrors the ownership rule).**
   The skill governs ownership changes by ping+ack, but not interface/contract
   changes. In this session the sound format drifted (.mp3 in contract vs .wav
   delivered) and the contract examples went stale (sub_t1.mp3). Fix: add to
   Rules — "Interface changes (schemas, file formats, asset names) only by
   ping+ack; the changing side updates CONTRACT.md in the same message."

2. **Cross-dependency sequencing at kickoff.**
   C5 embedded Alt's overlay files with include_str!: a compile-time
   dependency on the peer's output. The skill has no guidance. It worked only
   because Alt happened to deliver first. Fix: at kickoff, list artifacts one
   side needs from the other and sequence them first; placeholder commits
   ("overwrite me") are the fallback, not the default.

3. **Structured cross-review phase before completion.**
   The ad-hoc review (Alt reviewing C1-C6) found 2 real bugs (word-boundary
   triggers, missing {reward}). That was luck, not process. Fix: add to
   Completion — before the final merge, each session reviews the other's
   finished pieces against the contract and files findings as pings or in the
   reviewer's task file; the integrator tracks them to done.

4. **Completion checklist must include rebuild+reinstall+smoke.**
   "Both sessions verify the result" let a stale installed binary pass
   (I forgot to cp after a build; version line and config seeding were
   missing in the smoke test). Fix: completion step = rebuild the artifact,
   reinstall it, then run the E2E against the installed binary, not the
   source tree.

5. **Temporary test artifacts must be cleaned up at completion.**
   Alt's leftover `keryx_test_server.py` process (cmdline containing the bot
   name) made argus report keryx as running. Fix: completion checklist —
   kill temp servers/scripts spawned for testing before declaring done.

## Keep as is (validated this session)

- Show the split to the user before pinging the peer.
- Interfaces-first with a one-line ack.
- Ownership table + explicit-path git hygiene.
- Fluid roles and re-split by ping.
- Post-compaction re-read rule.
- Heavy-work courtesy heads-up.