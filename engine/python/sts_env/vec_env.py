"""``VecEnv``: the Python face of the batched native env (DESIGN §8).

::

    env = VecEnv(num_envs=4096, num_threads=None, seed=1234, config=dict(turn_cap=200))
    spec, layout, static = env.schema(), env.action_layout(), env.static_tables()
    ring = env.alloc_ring(T=257)          # dict of arrays [T, N, ...] (or env.bind_ring(d))
    final = env.alloc_final_pool(Kf=8)    # dict of arrays [N, Kf, ...] + final_gen
    env.reset(out_slot=0)
    for t in range(256):
        a = policy(ring, slot=t)          # reads obs[t], mask[t]
        env.step(a, out_slot=t + 1)       # writes the NEXT state into slot t+1 (GIL released)
    boot = env.gather_final()             # final rows for V(s_T) of truncated episodes

Buffers belong to Python. **Double-buffer rule:** slot ``s`` must not be rewritten before the
caller's copy of slot ``s`` has completed, and no bound array may be written by Python while a
``reset``/``step`` call runs.

Config keys (all optional): ``game`` ("sts", the real engine, by default; or "toy", the
placeholder test fixture), ``decision_cap`` (6000), ``turn_cap`` (200; a run episode naming none of them takes its character's decision cap, ``run_decision_cap(name)`` of its ``sts.character``: the Ironclad's ``RUN_DECISION_CAP`` 3,000, the Silent's own, higher, since 2026-12-15; and its character's turn cap, ``run_turn_cap(name)``: the Ironclad's ``RUN_TURN_CAP`` 30, the Silent's own, higher, since 2026-12-15; each on its own; the numbers live in ``sts_env::sts``'s two functions alone), ``stall_turns`` (0:
off; below), ``auto`` ({decision kind: "Agent"|"Random"|"FirstLegal"}), ``single_legal_auto`` (True), ``final_obs``
("truncated"|"all"), ``illegal`` ("flag"|"raise"; default: raise in debug builds, flag in
release builds), ``hand_dmg`` (True), ``max_auto_chain``, ``max_start_attempts`` (1000),
``crash_dir``; per game, ``sts`` or ``toy`` (below).

``sts`` (a dict) picks the episode sampler, how an episode seed becomes a combat:

- ``sampler="uniform"`` (the default): ``encounters``, a list of encounter keys drawn uniformly
  per episode (default ``["Cultist", "Jaw Worm"]``; any implemented key, e.g. "3 Cultists", "Jaw
  Worm Horde"), ``max_hp`` (80) and ``hp`` (default ``max_hp``);
- ``sampler="act1_starter_weak"`` / ``"act1_starter_strong"``: Exordium's weak or strong
  encounter pool at the game's own weights, restricted to the implemented encounters; the
  Ironclad starter at max HP 80 and HP 80, or uniform in ``[hp_min, 80]`` with ``hp_min``.
  These draw their own encounter and HP, so ``encounters``/``hp``/``max_hp`` are refused.
- ``sampler="file"`` with ``scenarios`` a path (``str`` or ``os.PathLike``; schema 1.6): each
  episode plays one row of a scenario file (NDJSON, one ``{"v": 1, "spec": <CombatSpec>,
  "meta": {...}}`` per line; the format is ``crates/sts-env/src/sts/scenario.rs``'s module docs) exactly as written, with the
  episode seed as its seed: its encounter and room, HP, deck, relics (counters included),
  potions, energy, hand size and ascension level, nothing added. The file is read and checked
  once, when the config is parsed (a bad line refuses the whole file, naming its line), into a
  compact table that the env's slots share (and that ``export_episode`` reuses while the env
  lives). ``scenario_pick`` chooses the row: ``"random"`` (the default; uniform, from a stream of
  the env's own) or ``"seed"`` (the seed with bit 63 cleared, modulo the row count, so seeds
  ``0..n``, or their evaluation forms ``i | 1 << 63``, visit every row of an ``n``-row file once,
  in order). The loadout keys (``encounters``, ``hp``, ``max_hp``, ``hp_min``, ``deck_extra``,
  ``relics_extra``, ``potions``, ``potions_random``, an ``ascension`` other than 0) are refused;
  ``content`` applies (every row must pass the mask). ``ep_stats.scenario`` is the row the
  episode played plus one (0 under the other samplers).

The uniform and act-1 samplers also take ``deck_extra``, cards added to the starter's ten (Java ids, ``"+"`` or
``"+n"`` for upgrades: ``["Armaments", "True Grit+"]``), ``relics_extra``, relics added after
Burning Blood (``["Gambling Chip"]``) with what their ``onEquip`` would do (the ten energy relics
raise ``energy_master``, Snecko Eye the hand size, Potion Belt adds two slots, Necronomicon its
curse, Du-Vu Doll counts the curses, Ancient Tea Set comes charged; the bottled relics are
refused), ``potions``, potions in the first of the Ironclad's three slots (five with Potion Belt;
``["Fire Potion"]``), and ``potions_random``, how many of the next slots get a potion drawn
per episode, uniformly over the ported potions (from a stream of the env's own); all default to
none, and only ported content is accepted. ``content`` is the content mode: ``"exact"`` (the
default) or ``"masked:implemented"`` (also ``"masked:all"``, ``"masked:<base64 bitset>"``): under a
mask every combat starts with the dungeon's card pools filtered (O9), so a deck may hold the random
card generators (Infernal Blade, Dead Branch, Enchiridion), and every spec must pass the mask;
``ep_stats.content_mask_id`` is then a nonzero digest of the mask.

``ascension`` (default 0): the ascension level of every episode (an int, 0-20), or a list of
levels one is drawn from per episode, uniformly over the entries (``[0, 20, 20]``: A20 two
times in three), from a stream of the env's own. The monsters' HP, damage and moves follow the
level. The act-1 samplers also apply the run-start effects the game applies on Exordium's floor
1: from A6 the run starts at 90% HP (72 of 80; with ``hp_min``, HP is uniform in
``[min(hp_min, start), start]``, ``start`` the run's starting HP at that level), from A10 Ascender's Bane joins the deck after the starter's ten cards, from A11 the
Ironclad has one potion slot fewer (``potions``/``potions_random`` must fit the fewest), and from
A14 the max HP is 75 (and the start 68). The uniform sampler takes the level as given, with none
of these effects. The level is public: ``scalars.ascension`` and ``ep_stats.ascension`` (schema
1.5).

``character`` (the multi-character port's step S9; ``"ironclad"``, ``"silent"``, ``"defect"`` or ``"watcher"``; absent: the
Ironclad, the same config byte for byte, ``config_repr`` included): the class every episode plays. Its starter loadout
replaces the Ironclad's above (the deck, Ascender's Bane after it from A10, the starter relic, the HP and its A14 loss,
the uniform sampler's default ``max_hp``), a Neow start embarks as it, the export's ``run`` line names it, and the
doors take its content only (``deck_extra``: its colour, the library's colorless cards and curses; ``relics_extra``: the
shared relics and its own; ``potions``, ``potions_random``, ``EnvEpisode.obtain_potion``: its potion pool). A scenario
row plays its own spec's ``character``; with the file sampler the key is an assertion (2026-12-14): a config naming
another class than the Ironclad is refused unless every row of its file is that class's (the file and the first other
row named; its Neow starts play the named class), and a config without the key plays each row as its own class, a Neow
start as the Ironclad, nothing checked (``sts_env.scenario_classes(path)`` names the classes of a file's rows). A class whose starter is not ported
yet (the Defect's, the Watcher's) starts at Neow only (``neow_fraction`` 1), and its run ends ``UNIMPLEMENTED`` at its
first unported class. The observation does not show the class (no column changes during the port).

``ep_stats`` records the draw (``encounter_id``, ``start_hp``, ``start_max_hp``,
``sampler_id``, ``ascension``, ``scenario``). ``debug_hand_dmg_hash=True`` also checks the canonical state hash around every
``hand_dmg`` (slow; tests). ``toy`` takes ``max_hp``, ``potion_chance_pct``, ``encounter`` and
``panic_per_mille``.

``episode`` ("combat", the default, or "act"; schema 1.8): what an episode is. Under "act" the
sampler's combat is the first room of an act played to its end: the row's seed's Exordium is
built and the combat entered at the node rule's map node (the first node of the floor's map row
whose room is the row's, else the nearest row with one, the floor adjusted; a boss row at the
boss node; notes/archive/m3.review.md item 1), and the episode goes on through the reward screens, the
map, rest sites, treasure rooms (events and shops as their engine tracks land) to the act's end
(outcome ``ACT_END``, terminated, the win: ``ep_stats.win`` 1, ``events.victory`` 1) or
``DEATH``. ``neow_fraction`` (0.0; act only; 0..=1): that fraction of the act episodes, chosen by
the episode seed, start as a whole run at Neow instead (the starter deck; the level drawn from
``neow_ascension``, an int or a list like ``ascension``, default ``[0, 20]``). The turn cap and the
stall rule apply per combat, the decision cap per episode. A row of Act 2 or 3 (M5) is entered on
its own act's map (the run's later acts built first, without play) and its act episode ends at
that act's end.
``final_act`` (act and run episodes; docs/research/2026-10-07-act4-plan.md; left out, **on for act
and run episodes** and off for combat episodes, the user's default since track HEART-ROWS; ``true``
with a combat episode is refused): a Neow start's
run has the final act on (``Settings.isFinalActAvailable``), and so does a row start, holding its
row's keys (spec ``final_act``, track HL-ENG: with ``neow_fraction`` < 1 every row of the scenario
file must carry it, a heart file such as ``2020-10-11-v4``'s ``train_a20_act23_heart.jsonl`` and
``train_a20_act4.jsonl``, which may hold Act-4 rows at TheEnding's rest site, ``room`` ``"rest"``;
so a config whose starts cannot hold the keys, plain rows, another sampler's starts or the
``exam``, sets ``"final_act": false``, the env as it was before the default; with the flag off a
row's keys are dropped and rest-site rows refused): the key hooks of
Acts 1-3 are live (the burning elite, Recall, the chests' sapphire key) and a run episode holding the
three keys at the Act-3 boss plays on through SpireHeart's door into Act 4 (TheEnding) and ends
``VICTORY`` at the Heart's death (``ep_stats.heart_killed`` 1) or ``DEATH``; without them it ends at
Act 3's VictoryRoom as before (``heart_killed`` 0). Schema 1.16 shows it: ``scalars`` 48-52
(``final_act``, ``ruby_key``, ``emerald_key``, ``sapphire_key``, ``facing_left`` while Surrounded),
the burning elite's node as the room symbol EMERALD (``map.symbol``, a MAP option's ``p2``), a
REWARD option's ``p3`` (its key-pair partner's row + 1: a chest's relic and sapphire key), the
Corrupt Heart's ``buffCount`` in ``monsters.aux0``, TheEnding's map.
``free_kill`` (false; schema 1.17; notes/design.md "The free-kill rule"): at every COMBAT_TURN
decision the env computes the free-kill set (each legal play cloned and settled to the win point:
the combat won with HP, max HP, gold, the deck, the potions and the persistent relic counters
unchanged, no hidden information read on the way, not Havoc; empty under a rule-off condition) and
writes it into ``scalars`` 53-55 (``free_kill_plays_0..2``: PLAY slot ``s`` is bit ``(s - 1) % 28``
of column ``53 + (s - 1) // 28``) and 56 (``free_kill_flags``: bit 0 END TURN's exemption, bit 1 a
rule-off condition holds) and, from schema 1.18, 57-59 (``free_kill_exempt_0..2``, packed the same way: the
plays the counter relics, Pen Nib, Nunchaku, Ink Bottle and Sundial, exempt from the penalty). Off, nothing is computed and the columns are 0. ``EnvEpisode.free_kill()``
reports the raw set, the rule-off condition and the exemption at any decision, whatever the flag.
``gold_escrow`` (false; schema 1.24; reward fix II, docs/research/2026-10-19-persistent-charges-design.md):
the thieves' escrow in ``monsters`` 21-22 at every decision (``stolen_gold``: a Looter's or Mugger's
``stolenGold``, the gold its hits took, returned as a STOLEN_GOLD reward if it dies; ``gold_at_risk``:
the same while its next move is its escape, intent ESCAPE after its Smoke Bomb; 0 for every other
monster) and, in act and run episodes, the step's permanent gold change in ``events`` 28-31:
``escrow_lost`` (the escrow an escaping thief takes; at the player's Smoke Bomb every thief's but the
escaped ones', and in a mugged room, one a thief escaped from, whose whole reward screen is shown
even so, the living ones' alone; under Ectoplasm the gold a theft takes, at once), ``room_gold_lost`` (1
at the step that forfeits the room's own gold reward: in a hallway the escape that leaves every monster
escaped, or the player's escape from a hallway or an elite that is not mugged), ``room_gold_x100`` (then
100 x the reward's expected gold, Golden Idol's bonus included, 0 under Ectoplasm: 1500 in a hallway)
and ``combat_gold_gained`` (Hand of Greed's gold on a fatal hit, Ceramic Fish's 9 for a card a fight
adds to the deck). Off, the six columns are 0 (the schema's column docs say the rest).
``key_forfeit`` (false; schema 1.25; run episodes that play the final act only, refused otherwise; a
training rule, the user's decision of 2026-10-20, notes/design.md "The key forfeit (2026-10-20)"): in
Act 3 the step after which the three keys can no longer all be held before the Act-3 boss ends the
episode as a loss: outcome ``FORFEIT`` (terminated, ``ep_stats.win`` 0, ``events.victory`` and ``death``
0; the step's events are its own, no HP added to ``hp_lost``, ``ep_stats.hp`` the HP at the end) with
``ep_stats.forfeit_keys`` the keys that step lost as bits (1 ruby, 2 emerald, 4 sapphire). The emerald
is lost when the current node's ``paths.green_key`` reads 2 (the network's own column: a MAP option
whose ``paths`` row reads 2 forfeits) or when the burning elite's room is left without its key (its
reward screen's Proceed, a Smoke Bomb out of its fight); the ruby at a choice other than Recall at Act
3's last campfire (row 14; Smith and Toke at their click); the sapphire when Act 3's last chest is
left without it (the linked relic's claim, Proceed, a closed Cursed Key chest left) unless Tiny Chest's
public counter makes a ``?`` ahead a chest, an ordinary ``?`` that could roll a chest not counted (and Wing
Boots or a Tiny Chest obtained later in Act 3 not foreseen: the errors forfeit runs that might have won). The env's auto chain stops at the forfeit. An exported
forfeited episode is ``capped`` (the game's run goes on). Off, nothing is computed: every observation,
event and outcome is 1.24's. The evaluation never sets it (the Heart rate stays exact).
``auto_claim_potions`` (**true** since 2026-11-01, the env's default by the user's "one set of defaults"; ``false`` is the
env of before the rule, the potion items the agent's; no schema change; the user's decision of 2026-10-20, notes/design.md
"Reward potions auto-claimed (2026-10-20)"): at every reward screen (COMBAT_REWARD: a fight's, a chest's,
an event's or Neow's, Cauldron's and Tiny House's), after the gold, the env claims each potion item a free
slot can hold, one auto-step per item, recorded in the episode's inputs as the gold claim is (so the export
replays it and the bridge sends it), and under Sozu each potion item (its claim only removes it); full slots
leave the item to the agent (discard, then the env claims it). A rule of play, unlike ``key_forfeit``: the evaluation and the bridge play by the
checkpoint's (``eval.warn_auto_claim_potions`` warns on a mismatch). Off, every episode is the env's of before.
``deck_select_no_potions`` (**true** since 2026-11-01, the env's default; ``false`` is the env of before, the potion verbs
at the grids; no schema change; the user's decision of 2026-10-27, docs/research/2026-10-27-completed-q-build-brief.md change
4): at a DECK_SELECT decision (the out-of-combat card grid) USE_POTION and
DISCARD_POTION are left out of the mask (and the ``potions`` table's ``can_use_now``/``can_discard`` read 0 there), a
mask-only convention like the reopens: the engine's legal set is untouched, every potion verb is legal again at the next
decision, and the auto chain takes the same steps. A rule of play (the bridge plays by the checkpoint's). Off, every
observation is the env's of before.
``afterstate_nodes`` (**true** since 2026-11-01, the env's default; ``false`` is the env of before, the forced
out-of-combat steps auto-applied; no schema change; the user's design of 2026-10-28, docs/research/
2026-10-28-afterstate-nodes-brief.md; `sts::mod`'s docs "Afterstate nodes"): out of combat no single-legal decision is
auto-applied, so every screen the game shows is a decision row: a forced map click, a reward screen's lone Proceed, a
campfire's lone option, an event's single Continue, a shop's lone Leave, a grid pick's Confirm are agent decisions with one
counted legal action (the rule's count: the potion verbs apart, which stay legal where a potion is held; the map screen
before every room is then the macro critic's afterstate node; the search never roots such a row). In combat the lone END_TURN
and an exact-k select's CONFIRM are the env's as before; the forced actions (the gold claims, the auto-claimed potions,
the chest, Match and Keep's picks under ``match_game_auto``) and the reopen and no-op masks stay, so no one-action row is a loop. The engine's legal set, the inputs applied
and the export line are untouched (the rows' actions are the inputs the env applied by itself; `auto_steps` counts them
no more). A rule of play (the bridge plays by the checkpoint's; `eval.warn_auto_claim_potions` warns on a mismatch). Off,
every episode is the env's of before. A trace set or a config recorded before 2026-11-01 that leaves one of these three keys
out played that rule off: it replays under ``false`` alone.
``match_game_auto`` (**true** since 2026-10-31, the user's decision and the env's default the same day: "one set of
defaults"; ``false`` is the env of before the rule, the agent's own picks; no schema change; `sts::mod`'s docs "Match and Keep
by rule"):
the env plays Match and Keep's card picks by a fixed rule and never emits a MATCH_GAME decision: at each MATCH_GAME decision
it flips the face-down card of the lowest board position (the ``options`` rows' order: a match takes its two cards out and
keeps the rest in order), one auto-step per pick recorded in the episode's inputs like the gold claim, so each of the five
attempts flips the two lowest positions still on the board and a missed pair is flipped again at every later attempt. The
first attempt pairs with chance 1/11 when the six pairs are distinct; at A15+ two of the six pairs are random curses, which
are one card one time in ten (four copies: then 10/66), so at A15+ about 4.0% of events add a curse and about 6.4% a non-curse
card (below A15, one curse pair: about 1.7% and 7.7%); the rest add nothing. The rule reads the mask alone, never a card's
identity. The event's one-button pages (INTRO, RULE_EXPLANATION, COMPLETE) are EVENT decisions as before (auto-applied, or
rows under ``afterstate_nodes``). A rule of play (the bridge plays by the checkpoint's; `eval.warn_auto_claim_potions` warns
on a mismatch, a checkpoint from before the default, whose configs leave the key out, included). A trace set or a config
recorded before 2026-10-31 that leaves the key out played the agent's picks: it replays under ``false`` alone.
``discard_only_for_waiting_potion`` (**true** since 2026-11-02, the day it was built, the env's default, "one set of
defaults"; ``false`` is the env of before: a held potion's DISCARD_POTION legal at every decision; the user's rule of
2026-10-29; no schema change; `sts::mod`'s docs "Discards only for a waiting potion"; a trace set or a config recorded before
2026-11-02 that leaves the key out played the discards of before: it replays under ``false`` alone): DISCARD_POTION is left
out of the mask (and the ``potions`` table's ``can_discard`` reads 0) unless every potion
slot is full (Potion Belt's two included), no Sozu is held, and an obtainable potion waits at the decision: a reward screen's
POTION item (every drop, Neow's, the Lab's, the Woman in Blue's), a shop potion unsold whose price as the shop shows it the
gold covers, or Knowing Skull's ask screen; in combat only a COMBAT_TURN with an Alchemize (the Silent's) in hand that
the engine's legal set plays now (since 2026-11-23; an Ironclad's combat episode has no discard legal under the key;
an Alchemize that autoplay takes from the draw pile is out of reach). A
mask-only convention like ``deck_select_no_potions``: the engine's legal set is untouched, a discard the rule allows is an
engine-legal input, and out of combat the auto chain takes the same steps under either setting of ``afterstate_nodes`` and
``auto_claim_potions`` (the single-legal rule counts a discard only where this rule allows it anyway; in combat a turn whose
only action beside the discards is END TURN, an unusable potion held with no playable card, becomes a lone END TURN the
single-legal rule auto-applies: one row fewer, the same inputs); the mask follows the
state at every decision (after the discard that frees a slot the second is illegal; after a purchase, a drink or a claim
the bits follow). A rule of play (the bridge plays by the checkpoint's; `eval.warn_auto_claim_potions` warns on a
mismatch); the trainer's and the search's hand edits of a row's potions recompute its DISCARD bits by the rule.
``run_ends_at_kill`` (**true** since 2026-11-03, the day it was built, the env's default, "one set of defaults", a bug fix;
``false`` is the env of before: the trailing row; the user's rule of 2026-11-03; no schema change; `sts::mod`'s docs "A
run-ending kill is terminal"; a trace set or a config recorded before 2026-11-03 that leaves the key out played the trailing
row: it replays under ``false`` alone): the step that kills the Heart, or Act 3's last boss in a run the VictoryRoom ends
(no final act, or the three keys not held), ends the episode ``VICTORY`` there (``ep_stats.heart_killed`` as before). Those
boss rooms open no reward screen, so the kill left one screen, the room's Proceed (a MAP decision of one legal action, turn
0) into the TrueVictoryRoom or the VictoryRoom, which under ``afterstate_nodes`` was a decision row nothing could be decided
at: its step paid the floor's credit and the win. Under the rule that Proceed is an auto-step of the killing step (the
single-legal rule applied to that one row), whose ``events`` then carry the Proceed's (``floor_delta`` 1, ``victory`` 1,
``auto_steps`` 1) beside the kill's; every earlier row, its events and the engine inputs are unchanged (the export line is
the same), so the rewards before the kill are the same to the bit and the kill's row gets the trailer's reward added. Not
this rule: A20's first Act-3 boss (its Proceed enters the second fight), Acts 1-2's boss rooms (a reward screen and the
chest), the Act-3 boss with the three keys (SpireHeart's door), a death (terminal at the step already). A no-op without
``afterstate_nodes``. A rule of play (the bridge plays by the checkpoint's: the Proceed is an input the env applied, which
the bridge sends to the real game as it sends the gold claim; `eval.warn_auto_claim_potions` warns on a mismatch).
``secret_portal_decline`` (**true** since 2026-11-11, the day it was built, the env's default, "one set of defaults";
``false`` is the env of before: the choice is the agent's; the user's rule of 2026-11-11: the agent never takes the Secret
Portal; no schema change; `sts::mod`'s docs "The Secret Portal by rule"; a trace set or a config recorded before 2026-11-11
that leaves the key out played the choice itself: it replays under ``false`` alone once a game of it meets the event): at
the first page of TheBeyond's one-time event Secret Portal (take the portal: the next room is the act's boss room, with no
map screen between; or leave) the env clicks leave, the game's own decline, one auto-step recorded as an input like the
gold claim (``events.auto_steps``), so no row is the portal's choice and every floor ends at a map selection screen or a
terminal (what the search's "+M ahead" close assumes). The event is drawn as before (every RNG stream untouched): a run
that never meets it is the same bit for bit under either setting, one that meets it differs only from the choice on. The
page after the decline (one button, which opens the map) is an EVENT decision as at every event's last page (auto-applied,
or a row of one counted action under ``afterstate_nodes``). A rule of play (the bridge plays by the checkpoint's: the
decline is an input the env applied, which the bridge sends to the real game; `eval.warn_auto_claim_potions` warns on a
mismatch).
``dome_intents_shown`` (false; **research only, never on in training**: stage 0 (b) of the Runic Dome chapter, 2026-12-11,
the most Dome can be worth to a policy, docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md; no schema change):
the observation treats Runic Dome as a plain energy relic: the monsters' ``intent``, ``intent_dmg`` and ``intent_hits`` are
drawn as without Dome and ``scalars.runic_dome`` reads 0; the relic stays in the ``relics`` table and the game is the same
game (Dome's one game-logic effect is its energy), so the trajectory, the masks and every other column are unchanged. The
determinizer still refuses a combat root under Dome (the labellers' root filters, which read ``scalars.runic_dome``, then
meet that refusal): the option serves greedy play. Off, every observation and ``config_repr`` is the env's of before.
``force_runic_dome`` (a fraction in ``0..=1``, **0: off**; a training and measurement rule: stage 4 of the Runic Dome chapter,
2026-12-11, docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md "how to get the network unstuck" step 1, so Dome
fights exist on the policy's own decks without its consent; at 1.0 the chapter's gauge, "Dome forced" against the own pick;
no schema change; `sts::mod`'s docs "Runic Dome forced"): in the episodes ``sts_env.force_dome_selected(seed, fraction)``
selects (a function of the episode's seed alone, nested in the fraction: the same games at every fraction above), at every
boss chest's relic choice (BOSS_RELIC: after the Act-1 and Act-2 bosses; Neow's boss swap is no such choice) that offers
Runic Dome while the player does not hold it, the env picks Dome by itself, one auto-step recorded as an input like the gold
claim (``events.auto_steps``; the export line replays it): the agent is not asked there, and its next row is the chest
room's Proceed (MAP) with Dome in ``relics``. A chest without Dome is the agent's as always; a game not selected, or whose
chests never offer Dome, is the same bit for bit. Search-pool copies and determinized worlds of a selected game force too
(the selection is the episode's seed, which they carry). Inert in combat episodes. Never in an evaluation derived from a
stored config: `eval.without_key_forfeit` drops the key (an explicit evaluation config may set it: the gauge). Off (absent or
0), every observation and ``config_repr`` is the env's of before.
``banned_cards`` (a list of cards, **[]: none**; the user's ``./play --ban``, 2026-12-28; no schema change; `sts::ban`'s docs
say what it covers): cards the agent does not pick, buy, upgrade into or play, each a Java id: both versions (``"Feel No
Pain"``), the upgraded one alone with ``+`` (``"Rampage+"``) or the un-upgraded one alone with ``-`` (``"Second Wind-"``). A
mask convention: the actions are left out of the mask and of the flags read from it (never so that no other action stays); the
engine's legal set is untouched, and a card another card plays at random may be a banned one. A key like any other: a training
run may set it, and an evaluation derived from a stored config keeps it. ``banned_cards_hold`` (false; the bridge's alone):
the mask keeps the banned actions, ``EnvEpisode.banned_actions()`` names them and the caller leaves them out, while the
observation's flags read as under the ban (as ``play_caps_hold``: no step of the env's own ends a human's turn). Without a
ban every observation and ``config_repr`` is the env's of before.
``exam`` (act only; schema 1.12; notes/design.md "The Act-2 exam"): ``{"encounters": [keys],
"heal": "ascension"}``. ``ACT_END`` is then not terminal: the run goes through the next act's
``dungeonTransitionSetup`` (the heal: 75% of the missing HP from A5, all of it below; the
``cardRng`` snap, ``blizzardPotionMod`` 0) into an elite fight on Act 2's floor 18 built from its
own deck, relics, potions and HP, the encounter drawn uniformly from ``encounters`` by the game's
seed. The exam's win ends the episode ``COMBAT_WON`` (the win: ``ep_stats.win`` 1,
``events.victory`` 1), a death ``DEATH``; ``ep_stats.exam_encounter_id``, ``exam_hp`` and
``exam_max_hp`` say which elite and what HP the run carried in (0 before the exam).
``export_episode`` returns two lines for such an episode: the act's (ending ``ACT_END``) and the
exam's scenario line. The exam refuses a scenario file with rows past Act 1.
``episode = "run"`` (M5, schema 1.13): the act episode's starts (a row entered by the node rule on
its own act's map, any act 1-3, or for ``neow_fraction`` of the episodes a run from Neow) played
on through every act's end to the run's end: the step that leaves a boss chest builds the next act
and lands on its map (``events.act_delta`` 1, the heal between acts in ``hp_healed``, no
``victory``), and the episode ends ``VICTORY`` (terminated, the win: ``ep_stats.win`` 1,
``events.victory`` 1; the VictoryRoom after the Act-3 boss, after both at A20) or ``DEATH``; a
later act whose content is not ported yet (exact content), or that the content mask closes, ends it
``UNIMPLEMENTED`` (truncated). Observed as an act episode on every act (``scalars.act`` moves, the
map and options tables, ``act_boss_id`` the act's own boss; A20's second Act-3 boss shows once its
room is entered). Its decision cap defaults to its character's (``sts_env.run_decision_cap``: ``RUN_DECISION_CAP`` for the Ironclad;
by the config's ``sts.character`` key alone, never by a scenario file's rows: a file-sampler run config without the key takes
the Ironclad's whatever class its rows are) and its combats' turn cap to its character's by the same rule
(``sts_env.run_turn_cap``: ``RUN_TURN_CAP``, 30, for the Ironclad; the Silent's her own since 2026-12-15, the number in
``sts_env::sts::run_turn_cap`` alone; the config's own values override both caps). The stall rule stays per combat, 20
turns under the trainer, and with the within-turn guard and the decision cap it is what bounds a loop under a higher turn
cap; a revive fight (Awakened One, the 3 Darklings) ends at the lower of ``revive_turn_cap`` (the trainer's 50) and the
turn cap, so under a turn cap above 50 at turn 51. Exported
as one v2 line with ``stop: "none"``. ``exam`` is refused. An act episode started in Act 3 ends at
``VICTORY`` too (its boss room's Proceed leads to the VictoryRoom). From schema 1.13 every episode
also writes ``ep_stats`` 26 ``start_act`` and 27 ``start_floor`` (where it started: the row's act
and floor after the node rule, act 1 floor 0 at Neow) and 28 ``last_encounter_id`` (its last
fight's encounter, id + 1; 0 before any).

The real game (DESIGN §7.7): an episode is one combat from the Ironclad starter loadout, and it
terminates when the combat ends (``outcome`` COMBAT_WON, DEATH or ESCAPED). Its decisions are COMBAT_TURN
and, from schema 1.1, the in-combat selects (DESIGN §7.3): HAND_SELECT (Armaments, Warcry, True
Grit+, Burning Pact, Gambling Chip, ...: SELECT_CARD on a hand row, then CONFIRM) and GRID_SELECT
(Headbutt, Exhume: SELECT_CARD on a GRID row of the ``cards`` table, a group of identical cards
that resolves to its first unpicked copy); each pick is one step, and a pick that leaves CONFIRM
as the only legal action is followed by an auto-applied CONFIRM. The ``scalars`` select block
(``select_*``, ``skip_meaning``) describes the screen; ``hand_dmg`` is -1 there. ``events`` carry the step's
``hp_lost``/``hp_healed``, ``dmg_taken``, ``dmg_dealt``, ``block_gained``, ``kills``,
``cards_played``, ``turns_ended`` and the terminal ``combat_won``/``death``. Seeds that spell a
trial name are skipped (``refused_seeds``). ``sts_env.export_episode(config, seed, actions)``
writes an episode (its seed and the agent's actions) as an export line v1 that ``sts-diff
--inputs-file`` replays against the real game.

From schema 1.2 the potions are actions: USE_POTION (slot x target row) at COMBAT_TURN and
DISCARD_POTION at every decision (never a potion use at a select); the ``potions`` table shows
each slot's potion with ``can_use_now``/``can_discard`` (= its mask bits) and ``potency``;
``events.potions_used`` counts uses (Fairy in a Bottle's at death too). A combat the player
escapes (Smoke Bomb) ends with outcome ``ESCAPED`` and ``events.escaped``, not as a win
(``combat_won`` 0). A draw-pile card whose position the player saw (Warcry, Headbutt, Pride put it
on top; every card under Frozen Eye) is its own ``cards`` row (``loc`` DRAW, ``pos`` = offset from
the top, ``pos_known``), until a draw takes it or the pile moves it to an unknown spot.

From schema 1.3 the in-combat card choice (Nilry's Codex, the Attack/Skill/Power potions) is
decision kind CARD_CHOICE: its cards are ``cards`` rows 10.. with ``loc`` OFFER_CHOICE (``pos`` =
their index on the screen), a pick is their SELECT_CARD and SKIP skips (``skip_meaning`` SKIP);
potions can be discarded there, not used. Values the game's UI shows are whitelisted:
``powers.amount2`` (Combust's HP loss), ``monsters.aux0``/``aux1`` (Hexaghost's lit orbs, The
Guardian's mode and mode-shift threshold) and ``relics.aux0`` (Art of War's and Necronomicon's
flags). From schema 2.2 ``relics`` has three more columns, appended (``[48, 9]``; every older
column at its offset): ``need_attack``, ``need_skill``, ``need_power``, in an Orange Pellets' row
at a combat decision 1 while a card of that type is still to be used this turn before the relic
removes the player's debuffs (1, 1, 1 at a turn's start and again right after a trigger); 0 in
every other relic's row and at every decision out of combat. From schema 2.3 ``powers`` has two more
columns, appended (``[64, 10]``; every older column at its offset): ``card_cost`` and
``card_free_to_play_once``, the held card's raw ``cost`` and ``freeToPlayOnce`` (Nightmare's copy, the
Bronze Orb's stolen card) with the values ``cards.cost`` and ``cards_b.free_to_play_once`` give a card
row (X-cost -1, unplayable -2); 0 on every other power row.

From schema 1.4 (the v1.1 freeze): ``events.elite_won``/``boss_won`` mark a won elite or boss
combat; a slime's split is neither a kill nor damage dealt; an intent the UI does not draw (a
dying or escaping monster, Runic Dome) is ``HIDDEN``, while ``UNKNOWN`` is a monster's own "?"
(e.g. a slime about to split, Hexaghost's Activate, Gremlin Wizard's charge); ``ep_stats.max_hp``
is the end max HP; the content mode is no longer in ``scalars`` (``ep_stats.content_mask_id``
keeps it).

From schema 1.5: ``scalars.ascension`` (41) and ``ep_stats.ascension`` (21), the episode's
ascension level (the ``sts`` config key ``ascension``).

From schema 1.6: the sampler ``FILE`` (``sampler_id`` 4) and ``ep_stats.scenario`` (22), the
scenario file's row an episode played plus one, so evaluation can pair results per scenario.

From schema 1.7: the no-forward-progress rule, ``stall_turns`` (0, off, by default; training and
evaluation set 20). At the start of each player turn the env reads a progress signature of the
combat (the player's HP, max HP, block up to 300 and Strength, and each monster's HP); once it has
not changed for ``stall_turns`` turns the combat ends as a loss: outcome ``STALLED`` (terminated,
not a win), ``events.stalled`` 1, the remaining HP added to ``events.hp_lost`` and
``ep_stats.hp`` 0, as a death would leave them (``events.death`` stays 0; no Fairy in a Bottle or
Lizard Tail fires: the game plays no death). ``scalars.no_progress_turns`` (42) is the count, 0
while the rule is off. An exported stalled episode is ``capped``, like a turn-capped one.

The within-turn guard (config only; no schema change), ``turn_stall_plays`` (0, off, by default;
``ppo.py`` sets 15): at every COMBAT_TURN decision the env reads the same signature and counts the
consecutive plays (PLAY and USE_POTION at COMBAT_TURN decisions; a play's hand, grid or card-choice
selections are not plays) in the current player turn after which it was unchanged; any change, a
new turn or a new combat resets the count. When it reaches ``turn_stall_plays`` the combat ends
exactly as the stall rule ends it (outcome ``STALLED``, ``events.stalled`` 1, the HP columns of a
death): loops that never end a turn (Hex + Medical Kit + Dark Embrace playing Dazed at 0 energy)
which the turn-counting rule cannot see. The count is not in the observation.

The play cap after a spent Invincible (config only; no schema change), ``invincible_turn_plays``
(0, off, by default; ``ppo.py --invincible-turn-plays``; the user's rule of 2026-12-17): a legality
mask, never an end. From the first COMBAT_TURN decision of a player turn at which a living monster's
Invincible stands at 0 (the Corrupt Heart's: no more damage can land on it this turn) and the
player's block is at least the most damage the monsters' moves can display against the player (the
number of ``scalars.incoming_max``: the shown attack, under Runic Dome the most over the public
belief), that many more card plays (PLAY at COMBAT_TURN decisions; a play's own selections stay
legal; USE_POTION is not counted) are legal in the turn; after them END_TURN is the only legal
action at the turn's COMBAT_TURN decisions (potions masked too), which ``single_legal_auto`` then
applies by itself. The condition is not read again once the count runs; the next turn starts
afresh. The count is not an observation column: the mask shows it.

The hard cap on a turn's cards (config only; no schema change), ``turn_card_plays`` (0, off, by
default; ``ppo.py --turn-card-plays``; the user's rule of 2026-12-17): the same kind of mask in every
fight. At a COMBAT_TURN decision at which ``scalars.cards_played_this_turn`` (the game's own count: a
copy played by Double Tap or Burst is a card of it) is at least that number, END_TURN is the only
legal action (potions masked too; a play's own selections stay legal), which ``single_legal_auto``
then applies by itself. The count is an observation column, so the policy can see the cap come.

The caps held (config only; the bridge's alone), ``play_caps_hold`` (false, by default): the two caps above are read and
counted and mask nothing; ``EnvEpisode.play_capped()`` says where one binds, and the caller plays END_TURN there.

The new-best count (config only), ``stall_best`` (False by default; ``ppo.py`` sets it): the
stall rule's count runs from the last turn start that set a new best (the monsters' summed HP below
its minimum so far in the combat, the monster set changed, the player's HP below its minimum or
max HP above its maximum, block up to 300 or Strength up to 50 above its maximum) instead of the
last change. Awakened One and the 3 Darklings keep the change-based count, and ``revive_turn_cap``
(0, off, by default; ``ppo.py`` sets 50) ends their combat at the first decision of the turn after
it: outcome ``TURN_CAP``, terminated, with the HP columns of a death whatever ``caps_lose`` says.

Caps that cost a death (config only), ``caps_lose`` (False by default; ``ppo.py`` sets it): the
turn cap and the decision cap end an episode **terminated** (outcome ``TURN_CAP`` or
``DECISION_CAP``, no final observation) with the HP columns of a death (the remaining HP added to
``events.hp_lost``, ``ep_stats.hp`` 0; ``events.stalled`` stays 0) instead of truncating it.

From schema 1.8 (the act episodes; the combat episodes' observations are unchanged): the
out-of-combat decision kinds are agent steps, one each. CHOOSE_OPTION row ``i`` is the decision's
``i``-th option, the ``i``-th row of the ``options`` table (``kind`` per ``option_kind``;
``content_id`` and ``p0..p6`` per kind: a MAP row's ``p0``/``p1``/``p2`` are the node's x, y and
room symbol and its ``ref_row`` the node's ``map`` table row; a REWARD row's ``content_id`` the
item's type (CARD 1, GOLD 2, RELIC 3, POTION 4, STOLEN_GOLD 5), ``p0`` its gold, ``p1`` its relic
id + 1, ``p2`` its potion id + 1; a CAMPFIRE row's ``content_id`` the option's class (REST 1,
SMITH 2, LIFT 3, TOKE 4, DIG 5, RECALL 6) and ``p0`` Rest's heal; a BOSS_RELIC row's
``content_id`` the relic id + 1; a CHEST row's the chest's size (SMALL 1, MEDIUM 2, LARGE 3, BOSS
4); a SINGING_BOWL row's ``p0`` 2; ``enabled`` = the row's mask bit). CONFIRM is the decision's
Proceed or confirm button and SKIP its skip or cancel (``skip_meaning``). A deck grid
(DECK_SELECT: a rest site's Smith or Toke) is picked through GRID rows with ``group`` DECK; a grid
over new cards out of combat (DECK_SELECT too: The Library's twenty, schema 1.14) through GRID
rows with ``group`` OFFER_GRID; a card
reward (CARD_REWARD) through OFFER_REWARD rows (``pos`` = screen index; the reward screen's card
items also show their cards as OFFER_REWARD rows with ``group`` = the item's index). Out of combat
the card table holds the master deck as DECK groups, the hand, pile, monster and power rows are
empty, the combat scalars are 0 and ``hand_dmg`` is -1. The ``map`` table (106 rows, row = y·7 +
x, 105 the boss) carries every node's symbol, its edge bits to (x−1, x, x+1) of the next row and
the ``dyn`` bits visited/current/reachable; ``scalars.act_boss_id`` names the act's boss and
``purge_cost`` the shop's removal price. A gold or stolen-gold reward is claimed by the env (an
auto-step; under ``auto_claim_potions`` a potion reward a free slot can hold too), a closed chest is opened by the env unless it is a non-boss chest under Cursed Key (so CHEST
is an agent decision only there), and a potion reward blocked only by full potion slots keeps DISCARD_POTION in the
single-legal count so the agent can make room. The reopens a skip made useless are left out of
the mask (DESIGN §6's reopen convention; the engine's legal list keeps them): the boss chest after
a boss relic SKIP, a card reward item after a card screen SKIP while the screen holds as many
RELIC items as at the skip (its REWARD row stays, with ``enabled`` 0), the merchant after the shop screen's SKIP (leave); a lone Proceed is then
auto-applied. Other no-op inputs are left out too: a DECK_SELECT's SKIP in its confirm step (the
lone CONFIRM is auto-applied, so a pick is one agent step) and in the campfire's Smith and Toke
and the shop's purge grids, a shop potion under Sozu, and the shop's purge when every purgeable
card is bottled. ``events`` gain ``floor_delta``, ``gold_delta``,
``cards_added``/``cards_removed``/``cards_upgraded``, ``relics_added``, ``potions_gained`` (the
step's deltas of the run state) and ``victory`` at ``ACT_END``; a combat that ends inside an act
writes ``combat_won``/``elite_won``/``boss_won`` (or ``escaped``) at that step. Exported act
episodes are v2 lines (``stop``, ``node``; a Neow start a ``run`` line). ``pool_roots`` determinizes
an out-of-combat state too (since b123, stage 3's run-level determinizer, ``sts_engine::determinize``:
the hidden future the public history leaves open is regenerated, nothing public or
history-determined moves). A combat root under Runic Dome is determinized too (since 2026-12-12: each world
holds, for every monster whose move the player cannot tell, a move drawn from the player's belief about it,
``sts_engine::move_dist``; the observation shows no intent there, so nothing public moves); what is refused
there, by name in the error's text, is a monster whose hidden move cannot be drawn (no recorded belief: a state
adopted in the middle of a fight, until that monster's turn; a belief that is not exact), and every such root
under the research-only ``dome_intents_shown``. With or without Runic Dome a world also draws again a base damage a
monster rolled at construction and the player has not seen (a Louse's bite, a Darkling's Nip: the observation shows
the range's midpoint for it either way).

From schema 1.11: the run's history-determined counters, written at every decision of act and
combat episodes alike: ``scalars`` 43-45 ``event_chance_monster``, ``event_chance_shop``,
``event_chance_treasure`` (the ``?`` room's running chances as integer per mille of the float,
rounded: 100, 30 and 20 at an act's start, each +100, +30, +20 per ``?`` roll with another
outcome and back to its start value on its own), 46 ``card_blizz_randomizer`` (5 at a run's start
and after a rare reward card, -1 per common down to -40; the card rewards Neow's three small potions,
Cauldron's purchase and Calling Bell draw and hide are left out: the column is the public value, the counter
before them moved by the commons shown since, until a rare) and 47 ``blizzard_potion_mod`` (0 at an
act's start, -10 per potion drop, +10 per fight without one; one exception: Colosseum's first
fight rolls a potion whose result is never shown, so the column keeps the last public value, the
mod less that roll, until the next act). A combat scenario shows its row's counters and an act's
start chances.

**The search pool** (``sts_env::search``; DESIGN §14; docs/research/2026-10-03-search-pool-api.md):
waves of cloned env slots a search expands and steps in batches, for one-step lookahead and
Gumbel-style search over determinized states. ``pool_roots(envs, det_seeds)`` copies the
episodes of the live envs ``envs`` (an env may appear several times) into a new wave of pool
slots, each determinized with its seed (the hidden draw order and the RNG streams resampled;
nothing public moves; under Runic Dome in combat a monster's hidden move too, drawn from the
player's belief about it; ``det_seeds=None`` keeps the true hidden state and is for tests only; a
state that cannot be determinized faithfully, in combat under Runic Dome a monster whose hidden
move cannot be drawn (above),
is marked broken and reported: ``strict=False`` returns ``(ids, failed)``, the default raises
``ValueError``), and returns the wave's slot ids. ``pool_expand(parents, actions, out)`` makes a
new wave of children: child ``k`` is slot ``parents[k]`` stepped with ``actions[k]`` through the
env's own step without the autoreset (mask validation, the auto chain, the no-forward-progress
rule, the caps, ``events``, ``ep_stats`` at an end), with its row in ``out[k]``: ``out`` is from
``alloc_pool_block(K)``, every obs and ring table shaped ``[K, ...]`` (a ring slot's layout, so
the featurizer and the reward code read a wave as a slot). A child that ended holds its final
observation (an all-zero mask after a true end; the cut decision after a cap) and can be
expanded no further; an ``ENGINE_ERROR`` child is broken. ``pool_step(slots, actions, out)``
steps distinct slots (of any waves) in place (playouts). ``pool_fork(parents, det_seeds)`` is
``pool_roots`` with pool slots as the sources: a new wave of copies of the slots ``parents``, each
determinized with its seed (a line's rerolls; ``None``: plain clones), with no step and no row.
``pool_clear()`` releases every slot (their
allocations are kept); ids are invalid afterwards. ``pool_release(ids)`` releases single slots while
every other id stays valid (a search whose lines outlive a call): a released id is refused from then
on, and its allocations go to the next waves. ``pool_shrink(keep)`` is ``pool_clear()`` plus freeing
the spare slots past ``keep`` (returned to the allocator for reuse in this process: an env kept after
a large wave). The pool never touches the envs.

Single-legal auto-apply (DESIGN §7.3): a decision with one legal option is applied by the env
and counted in ``events.auto_steps``; at COMBAT_TURN the full mask counts (a lone END_TURN is
auto-applied), elsewhere potion verbs are ignored; under ``sts.afterstate_nodes`` (the env's default since 2026-11-01) the
rule is off out of combat (above). ``turn_cap`` is per combat.

Episodes that end, or panic, before their first agent decision (possible with ``auto``) have
no transition to report: the env counts them (``empty_episodes``, ``start_errors``) and starts
the next seed, a queued evaluation seed included. After ``max_start_attempts`` in a row it
raises ``RuntimeError`` until a ``reset`` succeeds.
"""

from __future__ import annotations

from typing import Any

import numpy as np

from . import _native
from .preview import PREVIEW
from .rollout import FinalBatch, gather_final
from .schema import Schema


class VecEnv:
    def __init__(
        self,
        num_envs: int,
        num_threads: int | None = None,
        seed: int = 0,
        config: dict[str, Any] | None = None,
    ):
        self._core = _native.VecEnvCore(num_envs, num_threads, seed, config)
        self.num_envs = num_envs
        self.seed = seed
        self.config = dict(config or {})
        self._schema = Schema(self._core.schema())
        self._layout: dict[str, np.ndarray] | None = None
        self.ring: dict[str, np.ndarray] | None = None
        self.final: dict[str, np.ndarray] | None = None

    # -- description ---------------------------------------------------------------------
    @property
    def num_threads(self) -> int:
        return self._core.num_threads

    @property
    def engine_errors(self) -> int:
        """Panics caught so far: ``ENGINE_ERROR`` rows plus ``start_errors``."""
        return self._core.engine_errors

    @property
    def start_errors(self) -> int:
        """Panics while starting an episode (counted and skipped; no ring row)."""
        return self._core.start_errors

    @property
    def empty_episodes(self) -> int:
        """Episodes that ended before their first agent decision (counted and skipped)."""
        return self._core.empty_episodes

    @property
    def refused_seeds(self) -> int:
        """Seeds the game refused (trial-name seeds), consumed and skipped."""
        return self._core.refused_seeds

    @property
    def play_stalls(self) -> int:
        """Episodes the within-turn guard (``turn_stall_plays``) ended; their outcome is
        ``STALLED``, as the turn-counting rule's, so this counter tells the two apart."""
        return self._core.play_stalls

    @property
    def game(self) -> str:
        """The game behind the env: ``"sts"`` (the real engine) or ``"toy"``."""
        return self._core.game

    def schema(self) -> Schema:
        return self._schema

    def action_layout(self) -> dict[str, np.ndarray]:
        if self._layout is None:
            self._layout = dict(self._core.action_layout())
        return self._layout

    def static_tables(self) -> dict[str, np.ndarray]:
        return dict(self._core.static_tables())

    # -- buffers -------------------------------------------------------------------------
    def alloc_ring(self, T: int) -> dict[str, np.ndarray]:
        """Allocates and binds a zeroed ring ``[T, N, ...]``."""
        d = self._schema.alloc_ring(T, self.num_envs)
        self.bind_ring(d)
        return d

    def bind_ring(self, d: dict[str, np.ndarray]) -> None:
        """Binds caller-allocated ring arrays (e.g. numpy views of pinned torch tensors)."""
        self._core.bind_ring(d)
        self.ring = d

    def alloc_final_pool(self, Kf: int | None = None) -> dict[str, np.ndarray]:
        """Allocates and binds a zeroed final pool ``[N, Kf, ...]`` plus ``final_gen``."""
        d = self._schema.alloc_final_pool(self.num_envs, Kf or self._schema.default_kf)
        self.bind_final_pool(d)
        return d

    def bind_final_pool(self, d: dict[str, np.ndarray]) -> None:
        self._core.bind_final_pool(d)
        self.final = d

    # -- stepping ------------------------------------------------------------------------
    def reset(self, out_slot: int = 0) -> None:
        """Starts a new episode in every env and writes their first observations."""
        self._core.reset(out_slot)

    def step(self, actions: np.ndarray, out_slot: int) -> None:
        """Steps every env; writes obs/mask/events/done/ep_stats/final_ref into ``out_slot``."""
        a = np.ascontiguousarray(actions, dtype=np.int32)
        self._core.step(a, out_slot)

    def set_seed_queue(self, i: int, seeds: np.ndarray | list[int]) -> None:
        """Seeds for env ``i``'s next episodes, in order; the training stream resumes after."""
        self._core.set_seed_queue(i, np.ascontiguousarray(seeds, dtype=np.uint64))

    def seed_queue_len(self, i: int) -> int:
        return self._core.seed_queue_len(i)

    def episode_seeds(self) -> np.ndarray:
        """Each env's current episode's seed (uint64 ``[N]``): the episode whose decision the ring's newest slot holds
        (after a done step, the new episode's; the seed that started it, any refused or empty seed skipped), what its
        ``ep_stats`` will say at its end. O(N), no game state read (the trainer's rollout trace keys its rows by it)."""
        return self._core.episode_seeds()

    def gather_final(self, slots: slice | None = None) -> FinalBatch:
        """Gathers the final observations referenced in ``ring[slots]`` and releases the pool
        (restarting the per-env overflow count)."""
        if self.ring is None or self.final is None:
            raise RuntimeError("alloc/bind a ring and a final pool first")
        fb = gather_final(self.ring, self.final, self._schema, slots)
        self._core.release_final_pool()
        return fb

    def release_final_pool(self) -> None:
        self._core.release_final_pool()

    # -- the search pool (DESIGN §14) ------------------------------------------------------
    def alloc_pool_block(self, K: int) -> dict[str, np.ndarray]:
        """A zeroed output block for ``pool_expand``/``pool_step``: every obs and ring table
        shaped ``[K, ...]`` (a ring slot's layout)."""
        return {name: arr[0] for name, arr in self._schema.alloc_ring(1, K).items()}

    def load_episode(self, i: int, episode) -> None:
        """Copies an ``EnvEpisode``'s episode (the bridge's shadow env) into env ``i``, the search
        pool's clone of it, so ``pool_roots([i], seeds)`` searches from that decision (the bridge's
        play-time search, `sts_bridge.search`). Build this env with the episode's config. The ring
        is left alone: write the episode's ``observation()`` into env ``i``'s rows before a pass
        reads them. A ``step`` then plays the episode on (the doors tools' and
        `sts_train.heart_perturb`'s worlds, checked against the natural games in its tests); its end
        autoresets from env ``i``'s own seed queue, and its ``ep_stats`` game columns are the
        episode's own."""
        self._core.load_episode(int(i), episode)

    def env_deck(self, i: int) -> list[dict]:
        """Env ``i``'s master deck at its current decision, a dict a card (`EnvEpisode.deck`'s: ``id``, ``upgrades``, ``misc``,
        ``can_upgrade``, ``purgeable``, ``bottled``), in the order `edit_envs`' deck ops index."""
        return self._core.env_deck(int(i))

    def edit_envs(self, envs: np.ndarray | list[int], ops: list[str], out_slot: int) -> list[tuple[int, str] | None]:
        """Edits the running games of ``envs`` between two steps and re-reads their decisions into ring slot ``out_slot``, the
        one the last `reset` or `step` wrote (`sts_train.fastgen` ``--edit``). ``ops[k]``: env ``envs[k]``'s edits, a JSON
        list of the replay's ops (`sts_trace.schema.EDIT_OPS` but ``settle``), so that the game replays from its seed, its
        log and the same ops. Per env None, or ``(k, why)`` when op ``k`` was refused (``k`` 0: the game is as it was; the ops
        before another ``k`` stand)."""
        return self._core.edit_envs(np.ascontiguousarray(envs, dtype=np.int64), list(ops), int(out_slot))

    def pool_roots(self, envs: np.ndarray | list[int], det_seeds: np.ndarray | list[int] | None, strict: bool = True):
        """Copies the live envs' episodes into a new wave of pool slots, determinized with
        ``det_seeds`` (``None``: the true hidden state, tests only); returns their slot ids. A
        root that cannot be determinized (in combat under Runic Dome, a monster whose hidden move cannot be drawn:
        the module docs) is a broken slot: ``strict`` raises
        ``ValueError`` naming it (the wave was added all the same; ``pool_clear`` releases it),
        else ``(ids, failed)`` is returned with the batch indices."""
        e = np.ascontiguousarray(envs, dtype=np.int64)
        s = None if det_seeds is None else np.ascontiguousarray(det_seeds, dtype=np.uint64)
        start, n, failed = self._core.pool_roots(e, s)
        ids = np.arange(start, start + n, dtype=np.uint32)
        if not strict:
            return ids, np.asarray(failed, dtype=np.int64)
        if failed:
            raise ValueError(
                f"roots {failed[:8]}{'...' if len(failed) > 8 else ''} cannot be determinized (Runic Dome, or a game "
                "without determinization); pass strict=False to search the others"
            )
        return ids

    def pool_fork(self, parents: np.ndarray | list[int], det_seeds: np.ndarray | list[int] | None, strict: bool = True):
        """``pool_roots`` with pool slots as the sources: a new wave whose slot ``k`` is a copy of slot
        ``parents[k]`` (live slots of any waves, a slot may repeat), determinized with ``det_seeds[k]``
        (``None``: plain clones, each in its parent's world); returns their slot ids. Nothing is stepped
        and there is no output row: nothing public moves, so a parent's row and mask are its children's.
        A parent that was released, is broken or whose episode ended raises ``ValueError`` (nothing is
        added). A child that cannot be determinized (as a root: a monster's hidden move under Runic Dome) is a broken slot, as a root:
        ``strict`` raises ``ValueError`` naming it (the wave was added all the same), else ``(ids,
        failed)`` is returned with the batch indices. A child is the determinization of its parent's
        public state with its seed: of a root just made, ``pool_roots`` of its env with that seed. Three
        things a first determinization leaves are the child's too (``VecEnvCore::pool_fork``'s docs):
        the position of a stream it drew past the root's counter (``potionRng`` at a shop's unseen stock,
        about one such root in fifty; ``relicRng`` in a scenario or combat-spec episode that starts below
        the relic pools' five shuffles, once the line draws it); a relic the parent's line obtained while
        the reject record held it goes back into its pool, so the child can be offered a relic it owns
        (never when the line obtained no relic since its root, as in combat); a stopped game stays
        stopped."""
        p = np.ascontiguousarray(parents, dtype=np.uint32)
        s = None if det_seeds is None else np.ascontiguousarray(det_seeds, dtype=np.uint64)
        start, n, failed = self._core.pool_fork(p, s)
        ids = np.arange(start, start + n, dtype=np.uint32)
        if not strict:
            return ids, np.asarray(failed, dtype=np.int64)
        if failed:
            raise ValueError(
                f"children {failed[:8]}{'...' if len(failed) > 8 else ''} cannot be determinized (Runic Dome, or a "
                "game without determinization); pass strict=False to keep the others"
            )
        return ids

    # The caller may skip these together if neither the agent nor the search reads them.
    POOL_AUX = frozenset(("cards_draw", "next_hand", "counts", "hashes"))

    def pool_expand(self, parents: np.ndarray, actions: np.ndarray, out: dict[str, np.ndarray], *,
                    auxiliary: bool = True) -> np.ndarray:
        """A new wave: child ``k`` is slot ``parents[k]`` stepped with ``actions[k]``; its row is
        ``out[k]``. Returns the children's slot ids. With ``auxiliary=False`` the output arrays
        in ``POOL_AUX`` must still be supplied but are left untouched and must not be read."""
        p = np.ascontiguousarray(parents, dtype=np.uint32)
        a = np.ascontiguousarray(actions, dtype=np.int32)
        start, n = self._core.pool_expand(p, a, out, auxiliary=auxiliary)
        return np.arange(start, start + n, dtype=np.uint32)

    def pool_step(self, slots: np.ndarray, actions: np.ndarray, out: dict[str, np.ndarray], *,
                  auxiliary: bool = True) -> None:
        """Steps the slots (distinct, of any waves) in place; row ``k`` of ``out`` is ``slots[k]``'s.
        As in `pool_expand`, ``auxiliary=False`` leaves ``POOL_AUX`` unwritten."""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        a = np.ascontiguousarray(actions, dtype=np.int32)
        self._core.pool_step(s, a, out, auxiliary=auxiliary)

    def pool_step_chain(self, slots: np.ndarray, actions: np.ndarray, out: dict[str, np.ndarray], stop_kinds: int,
                        budget: np.ndarray) -> np.ndarray:
        """`pool_step` for lines that play by rule where they have no choice: slot ``slots[k]`` is stepped with
        ``actions[k]`` and then, while its episode goes on, its decision has exactly one legal action (the whole mask), is of
        no kind in ``stop_kinds`` (bit ``d`` set: decision kind ``d`` stops the chain) and fewer than ``budget[k]`` further
        steps were taken, with that one action. Returns the further steps taken (uint32 ``[K]``); row ``k`` of ``out`` is the
        last step's. The slots and the rows end as the same actions through `pool_step`, one call a step, leave them, byte
        for byte: only the calls, the encodes of the rows between and the caller's passes for them are saved. A budget is a
        uint32 (``0xFFFFFFFF``: no bound in practice); budgets of another type are converted, and a value outside
        ``[0, 2**32)`` or a non-integer type is refused (``ValueError``) rather than wrapped."""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        a = np.ascontiguousarray(actions, dtype=np.int32)
        b = np.asarray(budget)
        if b.dtype != np.uint32 and b.size:
            # (a cast would wrap: an int64 -1 into "no bound", 2**32 into 0)
            if b.dtype.kind not in "iu":
                raise ValueError(f"pool_step_chain: budget must be integers in [0, 2**32) (uint32), got dtype {b.dtype}")
            lo, hi = int(b.min()), int(b.max())
            if lo < 0 or hi > 0xFFFFFFFF:
                raise ValueError(f"pool_step_chain: budget must be in [0, 2**32) (uint32), got {lo if lo < 0 else hi}")
        b = np.ascontiguousarray(b, dtype=np.uint32)
        return self._core.pool_step_chain(s, a, out, int(stop_kinds), b)

    def pool_free_kill(self, slots: np.ndarray, actions: np.ndarray, audit: bool = False) -> np.ndarray:
        """The search's free-kill probe (track FK-3b) at the pool slots' decisions (distinct, of
        any waves), ``actions`` the lines' policy choices: int32 ``[K, 4]``, per slot the free-kill
        set as packed PLAY words (`layout.free_kill_mask`) and the flags (`layout.PROBE_*`;
        ``FREE_KILL_RULE_OFF``). A COMBAT_TURN decision passes a prefilter first (a loose bound on
        one play's damage against the remaining monsters' HP + block) and only then runs the
        detector, the policy's play first (alone when free). ``audit``: the full detector's set
        whatever the prefilter says (``PROBE_RAN`` still tells whether it passed)."""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        a = np.ascontiguousarray(actions, dtype=np.int32)
        if len(s) == 0:
            return np.zeros((0, 4), dtype=np.int32)
        return self._core.pool_free_kill(s, a, bool(audit)).reshape(len(s), 4)

    def pool_tally(self, slots: np.ndarray | list[int]) -> np.ndarray:
        """The preview's counters of the pool slots (live slots of any waves, a slot may repeat): int32
        ``[K, PREVIEW["tally_cols"]]``, the columns named by ``PREVIEW["tally"]`` (`sts_env.PREVIEW`), cumulative
        over each slot's episode, so a child's row minus its root's row is what its step did whose specifics are
        hidden or random (draws from hidden positions, shuffles, random cards and their classes, random discards,
        exhausts and hits, autoplays, random costs, deaths prevented, the hits each creature took by type). Nothing
        in the slots moves; the slots' tally is the game's `Tally`, which the `events` row never shows."""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        cols = PREVIEW["tally_cols"]
        if len(s) == 0:
            return np.zeros((0, cols), dtype=np.int32)
        return self._core.pool_tally(s).reshape(len(s), cols)

    def pool_world_sig(self, slots: np.ndarray | list[int], detail: bool = False) -> np.ndarray:
        """The world-dependence signatures of the pool slots (live slots of any waves, a slot may repeat; the engine's
        ``sts_engine::world``): uint64 ``[K, 2]``, a digest of everything a determinization resamples (every RNG
        stream's state, the seed, the hidden lists, pools, pre-rolls and the draw pile's order) and the count of the
        marked reads of it. A line whose slot's row equals its determinized root's row read nothing of the world: no
        draw, no stream re-created from the seed, no hidden structure read. So the same line from every other
        determinization of that root is the same byte for byte. ``detail``: the components instead, ``[K,
        len(world_sig_fields)]`` (`world_sig_fields`: one digest per stream and structure, then one count per kind of
        read), for a diagnostic that says which one moved. Nothing in the slots moves. **Hidden state goes into
        these words: they are for a search's bookkeeping alone and must never reach a network or an observation.**"""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        cols = len(self.world_sig_fields) if detail else 2
        if len(s) == 0:
            return np.zeros((0, cols), dtype=np.uint64)
        return self._core.pool_world_sig(s, bool(detail)).reshape(len(s), cols)

    def pool_stopped(self, slots: np.ndarray | list[int]) -> np.ndarray:
        """Whether each of the pool slots (live slots of any waves, a slot may repeat) is stopped: bool ``[K]``, True
        where the slot is broken or the engine has stopped its game (the real game's ``Game::error``: every step from it
        is an engine error). A determinization's own regeneration can stop **one world's** game alone (a list's roll
        that falls short under a content mask), which that world's root signature (`pool_world_sig`) does not show and
        no other world's line can speak for; so a search that plays one world's line for all the worlds of a root
        reads this of all K root slots first and plays every world of a root any of whose worlds is stopped
        (`sts_train.search`, module docs "One world for world-independent lines"). One field read a slot. Nothing in
        the slots moves."""
        s = np.ascontiguousarray(slots, dtype=np.uint32)
        if len(s) == 0:
            return np.zeros(0, dtype=bool)
        return self._core.pool_stopped(s).astype(bool)

    @property
    def world_sig_fields(self) -> list[str]:
        """The names of `pool_world_sig`'s detail columns (empty for a game with no world signature)."""
        return list(self._core.world_sig_fields())

    def preview_differ(self):
        """A ``PreviewDiff`` over this env's content (the Rust diff of the preview's children into the ``preview``
        array, `sts_env.preview`'s contract; `sts_train.preview.compute` drives it): ``differ.diff(roots,
        root_tally, children, child_tally, child_select, child_root, child_action, k, out)``. Its scratch is reused:
        one per thread of use."""
        return self._core.preview_differ()

    def pool_release(self, ids: np.ndarray | list[int]) -> None:
        """Releases the slots ``ids`` (distinct live slots of any waves) while every other id stays valid: their
        allocations go to the next waves, and each id is refused from then on (``ValueError``: "slot N was
        released"). An id that does not exist, was released already or is named twice raises ``ValueError``, and
        then nothing is released. A search whose lines outlive a call (the asynchronous macro search) gives back
        each line's slot as it closes; ``pool_clear`` still frees the rest."""
        self._core.pool_release(np.ascontiguousarray(ids, dtype=np.uint32))

    def pool_clear(self) -> None:
        """Releases every pool slot; ids are invalid afterwards."""
        self._core.pool_clear()

    def pool_shrink(self, keep: int = 0) -> None:
        """``pool_clear``, then frees every spare slot past the first ``keep`` (the GIL released): a long-lived env
        whose pool grew to a large wave (~0.3 MB a slot in a run) stops holding it, and an env about to be dropped
        drops cheaply. The memory is returned to the allocator for reuse in this process, not to the OS (measured on
        xxxxxx: the RSS stays until the env's worker threads allocate again). ``pool_capacity`` is at most ``keep``
        afterwards."""
        self._core.pool_shrink(int(keep))

    @property
    def pool_len(self) -> int:
        """Slot ids handed out since the last ``pool_clear`` (the next id): a released slot keeps its id, so this
        counts it (``pool_live`` does not)."""
        return self._core.pool_len

    @property
    def pool_live(self) -> int:
        """Live pool slots: made since the last ``pool_clear`` and not released."""
        return self._core.pool_live

    @property
    def pool_capacity(self) -> int:
        """Pool slots that exist, live or spare (``pool_clear`` and ``pool_release`` keep their allocations): it
        settles at the largest live total since the env was built, so it is the pool's memory in slots."""
        return self._core.pool_capacity

    def __repr__(self) -> str:
        return (
            f"VecEnv(num_envs={self.num_envs}, num_threads={self.num_threads}, seed={self.seed}, "
            f"game={self._schema.game!r}, schema={self._schema.version})"
        )
