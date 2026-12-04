"""The golden test's bridge: the trained network plays the real game through CommunicationMod.

docs/research/2026-10-05-golden-test-handoff.md is the plan; notes/communication-mod-notes.md
collects the bridge's requirements. Numpy only (CLAUDE.md's exception for the bridge: inference
in pure numpy on the Mac).

- ``gamedir``: the game's own working directory (``ext-tools/bridge-game/``), the pinned profile
  written into it before every launch, so the user's saves and ModTheSpire settings stay untouched.
- ``launch``: starts the game through ModTheSpire with BaseMod and CommunicationMod, hands the
  agent its job and waits for its result (Act 1 by default; ``--full-run`` the whole run, to the
  Heart with the three keys or the Act-3 boss's VictoryRoom; heart runs, the final act on, unless
  ``--act3-only``).
- ``agent``: the process CommunicationMod spawns; speaks its protocol on stdin/stdout.
- ``seeds``: SeedHelper's seed strings.
- ``summary``: a run's table (each room, the agent's choices, HP and gold), from its messages;
  ``launch`` prints it when the game has closed.
"""
