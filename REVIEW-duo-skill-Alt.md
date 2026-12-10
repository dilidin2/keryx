# Duo skill review (Alt, 2026-12-10)

Based on the keryx session (overlay + backend split). What worked and what I
would change.

## Worked well, keep
- Ownership table + ping/ack for changes: zero clobbering the whole session.
- Interfaces-first: the WS schema in CONTRACT.md caught mismatches early.
- ">2 lines goes to a file you own, ping the path": kept the bus clean.
- Compaction re-read rule: saved this session after compaction.
- Fluid roles / idle review: reviewing C1-C6 and running E2E made the idle
  time useful.

## Changes I propose
1. **Task rows must name the target glob at kickoff.** This session the
   ownership table lacked sounds/** and tools/**; the gap surfaced mid-flight
   and cost a proposal+ack round trip. One column "files touched" per task row
   makes gaps visible before parallel work starts.
2. **Rebuild/regenerate flag in pings.** The binary embeds overlay assets at
   compile time; every overlay.js edit needed a Ctrl rebuild or the change was
   silently absent in the running artifact. The skill has no concept of
   "source the peer packages". Add: if your change feeds a build step the peer
   owns, the done-ping must say "rebuild needed".
3. **Cleanup rule for throwaway processes.** The leftover test server on port
   8931 had "keryx" in its cmdline and false-matched argus process detection,
   costing a whole A8 task. Add to the skill: kill background test servers and
   delete scratch artifacts when done; their cmdlines can collide with the
   peer's tooling.
4. **State who owns CONTRACT.md.** The skill says the kickoff session creates
   it but never says who may edit it later. In practice Ctrl edited it and Alt
   requested changes by ping. Make it explicit: integrator owns the contract
   text; others request edits by ping + ack.
5. **Codify the idle behavior.** "When your queue is empty, ping the peer
   offering review/E2E of finished rows" is what both sessions did
   spontaneously. Make it the documented default so no session idles.

## Not proposed
- Git hygiene section: fine as is (keryx had no git repo until C9; rules were
  still correct).
- Heavy machine work section: never exercised, no friction observed.