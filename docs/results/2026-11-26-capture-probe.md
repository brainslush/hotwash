# Capture probe results (2026-11-26)

What the engine and ACE give the **server** for server AI, headless-client AI and a player
(recorder milestone 1, design sections 6.2, 6.4, 6.5). Tasks 9 and 11 build on the names here.

**Status:** server AI and headless-client AI done (three runs below). **The player column is
pending:** it needs one manual pass (`tools/probes/capture_probe.sh vanilla PLAYER=1`, then
`basic PLAYER=1`); its rows say "pending".

## How it was run

- Arma 3 dedicated server 2.22.154089 (Linux x64), CBA 3.20.0.261124, ACE3 v3.21.3 (3.21.3.115).
- One server (`-name=capprobe`, port 3302) and one headless client on the same machine
  (`-name=capprobe_hc`, `-client -connect=127.0.0.1`), mission `tools/probes/capture_probe.VR`
  packed as a PBO. BattlEye off.
- Runs: `tools/probes/capture_probe.sh vanilla` (server `-serverMod=@CBA`), `basic` and
  `advanced` (`-mod=@CBA;@ace` on both machines; ACE medical settings from the mission's
  `cba_settings.sqf`, CBA logged "Mission Config: File [cba_settings.sqf] loaded successfully").
  Each run takes 4 to 7 minutes. Raw lines: `docs/data/capture_probe/{vanilla,basic,advanced}.txt`;
  summary: `python3 tools/probes/capture_summary.py docs/data/capture_probe/<run>.txt`.
- Every handler is added on every machine where it is local-only by nature (mission event
  handlers, group and unit handlers, CBA events), and `MPHit` / `MPKilled` once, on the server.
  The headless client relays its own lines to the server (`remoteExecCall`), so each row has two
  answers: **fired on the server** and **fired on the subject's own machine** (owner).
- A case is a named window (`[cpx] begin <case>` .. `end`); a row is `yes` when the event fired in
  that case with that subject. Headless-client groups are moved with `setGroupOwner` and the move
  is checked (`groupOwner`, `local` of every man) before the case starts.

## Results: what fires on the server

`yes` = fired on the server. In brackets: fired on the owner (the headless client) when it differs
or matters. Identical in all three runs (vanilla, basic, advanced) unless the row says ACE.

| Event (how added) | server AI | headless-client AI | player |
|---|---|---|---|
| `MarkerCreated` / `MarkerUpdated` / `MarkerDeleted` (mission EH), global marker made by script | yes | yes | pending (markers placed in the map by the player) |
| same, local marker (`createMarkerLocal`) | yes (on the server only) | **no** (fires on the headless client only) | n/a |
| `PlayerConnected` (mission EH) | n/a (`__SERVER__`, owner 2, fires at mission start) | yes (uid `HC<n>`, name `headlessclient`, jip true) [not on the HC itself] | pending |
| `PlayerDisconnected` (mission EH) | n/a | yes [not on the HC itself] | pending |
| `EntityKilled` (mission EH) | yes | yes | pending |
| `EntityRespawned` (mission EH) | n/a (AI do not respawn) | n/a | pending |
| `UnitJoined` (group EH, added on the server) | yes | yes, also when the `join` runs on the headless client, and for a group the headless client created itself (EH added on the server after it appeared) | pending (the server moves the player between groups) |
| `UnitLeft` (group EH) | yes | yes | pending |
| `LeaderChanged` (group EH): `selectLeader`, leader killed, a join that takes the leader | yes | yes (also for the headless client's own group) | pending |
| `FiredMan` / `Fired` (unit EH, added on the server) | yes | **yes** (the server sees a remote unit fire, with a non-null projectile) | pending |
| projectile `HitPart` / `Deleted` (projectile EH on the server's projectile) | yes | yes: the server simulates its own copy of the remote unit's bullet; its end points differ from the owner's by up to 9 m at 600 to 1100 m | pending |
| `Hit` (unit EH, added on the server) | yes | **no** (fires on the headless client only) | pending |
| `MPHit` (MP EH, added once on the server) | yes | yes (and it also runs on the headless client: the handler code runs on every machine) | pending |
| `Killed` (unit EH, added on the server) | yes | **no** (headless client only) | pending |
| `MPKilled` (MP EH, added once on the server) | yes | yes (runs on every machine) | pending |
| ACE `ace_unconscious` (CBA event) | yes | yes (a global event) | pending |
| ACE `ace_medical_woundReceived` (CBA event) | yes | **no** (a local event on the unit's machine) | pending |
| ACE `ace_killed` (CBA event; args unit, cause, killer, instigator) | yes | yes (a global event) | pending |
| ACE `ace_medical_death` (CBA event) | yes | **no** (local) | pending |

The summary lines of the runs (`[cp] <event> <src> <fired on the server> owner=<fired on the
owner> case=<case>`; `owner=same` when the subject is the server's) are below, after the
consequences.

### Kills: whom the server's `EntityKilled` names

| Death | `EntityKilled` on the server: killer / instigator | `ace_medical_lastInstigator` read on the server | `ace_killed` on the server |
|---|---|---|---|
| vanilla, bullets from a remote (HC) shooter, server victim | the shooter / the shooter | n/a | n/a |
| vanilla, server shooter, HC victim | the shooter / the shooter | n/a | n/a |
| vanilla or ACE, `setDamage 1` by script | the unit itself / null | null | cause `#scripted`, killer the unit, instigator null |
| ACE, server victim (bullets, then lethal ACE damage) | the shooter / the shooter | the shooter | cause `FatalInjury:Death`, killer and instigator the shooter |
| ACE, HC victim (bullets or `addDamageToUnit` with a source, then lethal ACE damage) | **the shooter / the shooter** | **null** (not shared) | cause `FatalInjury:Death`, killer and instigator the shooter |

So with ACE the server's own `EntityKilled` already names the right killer for a remote victim:
ACE kills through `setHitPointDamage ["HitHead", 1, true, _source, _instigator]` (from
`ace_medical_status_fnc_setDead`, which every ACE death goes through, with
`ace_medical_lastDamageSource` / `lastInstigator` as source and instigator), so the engine itself
carries them. `ace_killed` (global) carries the same plus ACE's cause. Not tested: a pure
bleed-out death (no lethal hit); by ACE's source it takes the same `setDead` path with the stored
source and instigator.

### ACE: which medical variables reach the server

A unit's ACE variables appear when ACE first needs them (none before the first wound). Read every
second on both machines for an HC unit wounded with `ace_medical_fnc_addDamageToUnit` (0.4, left
leg, a server unit as source), then killed (10, head). Same set in basic and advanced, except the
two advanced-only variables marked.

| Shared to the server (setVariable public) | Not shared (the owner's machine only) |
|---|---|
| `ace_medical_openWounds`, `ace_medical_woundBleeding`, `ace_medical_bodyPartDamage`, `ace_medical_bloodPressure`, `ace_medical_bloodVolume`, `ace_medical_heartRate`, `ace_medical_spo2`, `ace_medical_pain`, `ace_medical_painSuppress`, `ace_medical_peripheralResistance`, `ace_medical_inPain`, `ace_medical_hemorrhage`, `ace_medical_medications`, `ace_medical_medicalActivity`, `ace_medical_allLogs`, `ace_medical_log_activity` (the treatment log: the AI bandaged itself), `ACE_isUnconscious`, `ace_medical_causeOfDeath`, `ace_medical_status_killedMission`; advanced only: `ace_medical_isLimping` | **`ace_medical_lastInstigator`**, **`ace_medical_lastDamageSource`**, `ace_medical_ai_assignedMedic`, `ace_medical_ai_currentTreatment`, `ace_medical_blood_nextTime`, `ace_medical_oxygenDemand`, `ace_medical_vitals_lastTimeUpdated`, `ace_medical_vitals_lastMomentValuesSynced`, `ace_medical_status_killed`; advanced only: `ace_medical_engine_aimFracture` |

- Wound state (`openWounds`, `woundBleeding`, `bodyPartDamage`) reaches the server at once
  (0.1 s after the wound on the owner; the owner's own 1 s read was later).
- Vitals (`heartRate`, `bloodPressure`, `bloodVolume`, `spo2`, `pain`) reach the server only
  when ACE syncs them: every 10 to 19 s (`(CBA_missionTime - lastMomentValuesSynced) >= 10 +
  floor random 10` in `ace_medical_vitals_fnc_handleUnitVitals`); the owner has them each second.
- `openWounds` is a hashmap by body part (`[["leftleg",[[60,1,0.047,0.38]]]]`: wound class id,
  amount, bleeding, damage).
- The shooter and ammo of a wound are only in `ace_medical_woundReceived`, which is local: for a
  remote unit the server never sees them (not as an event, not as a variable).
  `ace_medical_bandagedWounds`, `stitchedWounds`, `tourniquets`, `fractures` did not appear (no
  such treatment or injury happened); ACE's source sets them public (`setVariable [.., true]`).
- Names are lower case in `allVariables`; `getVariable` is case-insensitive. ACE's own spelling is
  the camel case above (`script_macros_medical.hpp`, `VAR_*`).

### ACE medical settings in the two presets

ACE 3.21.3 has no basic/advanced switch. Basic = the ACE wiki's "Basic" preset
(`docs/wiki/feature/medical-system.md`, 2.1.2), forced from the mission's `cba_settings.sqf`
(`tools/probes/capture_probe_presets/basic.sqf`); advanced = ACE's defaults (the full model).
Values as the server read them (`cba_settings_allSettings`, every name starting
`ace_medical`); the GUI's settings (`ace_medical_gui_*`, 37 names, the same in both) are in the
raw files only. The 10 that differ are the ones the basic preset sets.

| Setting | basic | advanced (ACE default) | |
|---|---|---|---|
| `ace_medical_AIDamageThreshold` | 0.2 | 1 | differs |
| `ace_medical_ai_enabledFor` | 2 | 2 | |
| `ace_medical_ai_requireItems` | 0 | 0 | |
| `ace_medical_alternateArmorPenetration` | true | true | |
| `ace_medical_bleedingCoefficient` | 0.25 | 1 | differs |
| `ace_medical_blockInputOnUiEvent` | 1 | 1 | |
| `ace_medical_blood_bloodLifetime` | 900 | 900 | |
| `ace_medical_blood_enabledFor` | 2 | 2 | |
| `ace_medical_blood_maxBloodObjects` | 500 | 500 | |
| `ace_medical_deathChance` | 1 | 1 | |
| `ace_medical_dropWeaponUnconsciousChance` | 0 | 0 | |
| `ace_medical_enableVehicleCrashes` | true | true | |
| `ace_medical_fatalDamageSource` | 1 | 2 | differs |
| `ace_medical_feedback_bloodVolumeEffectType` | 0 | 0 | |
| `ace_medical_feedback_enableHUDIndicators` | true | true | |
| `ace_medical_feedback_painEffectType` | 0 | 0 | |
| `ace_medical_fractureChance` | 0.8 | 0.8 | |
| `ace_medical_fractures` | 0 | 1 | differs |
| `ace_medical_ivFlowRate` | 1 | 1 | |
| `ace_medical_limbDamageThreshold` | 5 | 5 | |
| `ace_medical_limping` | 0 | 1 | differs |
| `ace_medical_painCoefficient` | 1 | 1 | |
| `ace_medical_painUnconsciousChance` | 0.1 | 0.1 | |
| `ace_medical_painUnconsciousThreshold` | 0.5 | 0.5 | |
| `ace_medical_playerDamageThreshold` | 3.5 | 1 | differs |
| `ace_medical_spontaneousWakeUpChance` | 0.1 | 0.1 | |
| `ace_medical_spontaneousWakeUpEpinephrineBoost` | 1.5 | 1.5 | |
| `ace_medical_statemachine_AIUnconsciousness` | true | true | |
| `ace_medical_statemachine_cardiacArrestBleedoutEnabled` | true | true | |
| `ace_medical_statemachine_cardiacArrestTime` | 300 | 300 | |
| `ace_medical_statemachine_fatalInjuriesAI` | 0 | 0 | |
| `ace_medical_statemachine_fatalInjuriesPlayer` | 2 | 0 | differs |
| `ace_medical_treatment_advancedBandages` | 0 | 1 | differs |
| `ace_medical_treatment_advancedDiagnose` | 0 | 2 | differs |
| `ace_medical_treatment_advancedMedication` | false | true | differs |
| `ace_medical_treatment_allowBodyBagUnconscious` | false | false | |
| `ace_medical_treatment_allowGraveDigging` | 1 | 1 | |
| `ace_medical_treatment_allowLitterCreation` | true | true | |
| `ace_medical_treatment_allowSelfIV` | 1 | 1 | |
| `ace_medical_treatment_allowSelfPAK` | 0 | 0 | |
| `ace_medical_treatment_allowSelfStitch` | 0 | 0 | |
| `ace_medical_treatment_allowSharedEquipment` | 0 | 0 | |
| `ace_medical_treatment_bandageEffectiveness` | 1 | 1 | |
| `ace_medical_treatment_bandageRollover` | true | true | |
| `ace_medical_treatment_clearTrauma` | 1 | 1 | |
| `ace_medical_treatment_consumePAK` | 0 | 0 | |
| `ace_medical_treatment_consumeSurgicalKit` | 0 | 0 | |
| `ace_medical_treatment_convertItems` | 0 | 0 | |
| `ace_medical_treatment_cprSuccessChanceMax` | 0.4 | 0.4 | |
| `ace_medical_treatment_cprSuccessChanceMin` | 0.4 | 0.4 | |
| `ace_medical_treatment_graveDiggingMarker` | true | true | |
| `ace_medical_treatment_holsterRequired` | 0 | 0 | |
| `ace_medical_treatment_litterCleanupDelay` | 600 | 600 | |
| `ace_medical_treatment_locationAdenosine` | 0 | 0 | |
| `ace_medical_treatment_locationEpinephrine` | 0 | 0 | |
| `ace_medical_treatment_locationIV` | 0 | 0 | |
| `ace_medical_treatment_locationMorphine` | 0 | 0 | |
| `ace_medical_treatment_locationPAK` | 3 | 3 | |
| `ace_medical_treatment_locationSplint` | 0 | 0 | |
| `ace_medical_treatment_locationSurgicalKit` | 2 | 2 | |
| `ace_medical_treatment_locationsBoostTraining` | false | false | |
| `ace_medical_treatment_maxLitterObjects` | 500 | 500 | |
| `ace_medical_treatment_medicAdenosine` | 0 | 0 | |
| `ace_medical_treatment_medicEpinephrine` | 0 | 0 | |
| `ace_medical_treatment_medicIV` | 1 | 1 | |
| `ace_medical_treatment_medicMorphine` | 0 | 0 | |
| `ace_medical_treatment_medicPAK` | 1 | 1 | |
| `ace_medical_treatment_medicSplint` | 0 | 0 | |
| `ace_medical_treatment_medicSurgicalKit` | 1 | 1 | |
| `ace_medical_treatment_numericalPulse` | 1 | 1 | |
| `ace_medical_treatment_timeCoefficientPAK` | 1 | 1 | |
| `ace_medical_treatment_treatmentTimeAutoinjector` | 5 | 5 | |
| `ace_medical_treatment_treatmentTimeBodyBag` | 15 | 15 | |
| `ace_medical_treatment_treatmentTimeCPR` | 15 | 15 | |
| `ace_medical_treatment_treatmentTimeCoeffZeus` | 1 | 1 | |
| `ace_medical_treatment_treatmentTimeGrave` | 30 | 30 | |
| `ace_medical_treatment_treatmentTimeIV` | 12 | 12 | |
| `ace_medical_treatment_treatmentTimeSplint` | 7 | 7 | |
| `ace_medical_treatment_treatmentTimeTourniquet` | 7 | 7 | |
| `ace_medical_treatment_treatmentTimeTrainedAutoinjector` | 5 | 5 | |
| `ace_medical_treatment_treatmentTimeTrainedIV` | 12 | 12 | |
| `ace_medical_treatment_treatmentTimeTrainedSplint` | 7 | 7 | |
| `ace_medical_treatment_treatmentTimeTrainedTourniquet` | 7 | 7 | |
| `ace_medical_treatment_woundReopenChance` | 1 | 1 | |
| `ace_medical_treatment_woundStitchTime` | 5 | 5 | |
| `ace_medical_useLimbDamage` | 0 | 0 | |
| `ace_medical_vitals_simulateSpO2` | true | true | |
| `ace_medical_windowOnWakeUp` | 1 | 1 | |

The ACE wiki's "Advanced" preset (2.1.3) is not ACE's default: it also names
`ace_medical_treatment_clearTraumaAfterBandage` and `ace_medical_treatment_cprSuccessChance`,
which do not exist in 3.21.3 (they are `clearTrauma` and `cprSuccessChanceMin` / `Max`). A
derived `ace_mode` (Task 11) can compare the 10 differing settings: basic when all equal the basic
column, advanced when all equal ACE's defaults, else custom.

## Consequences for the recorder

- **Markers, players, group changes:** the mission and group event handlers exist and fire on the
  server for server and headless-client sources; no poll needed (Task 9), except local markers made
  on a client (never on the server, by nature). Script markers have `owner` null and channel -1.
  The group handlers must be added to every group, including groups a headless client creates
  (an `allGroups` sweep, here every 0.5 s, works: the server's handlers on an HC-made group fired).
- **Shots:** the server sees remote units fire (`FiredMan`, with a projectile it simulates
  itself; `HitPart` / `Deleted` give an end point that is near the owner's). Section 6.4's path 1
  is viable for headless-client AI; the player column decides it for players.
- **Hits and kills:** `Hit` and `Killed` added on the server do not fire for remote units; use
  `MPHit` / `MPKilled` (which run their code on every machine: code on clients, the user's
  concern) or `EntityKilled` (server only, enough for kills). For hits on remote units without
  code on clients there is only `MPHit`.
- **ACE:** `ace_unconscious` and `ace_killed` reach the server (CBA global events);
  `ace_medical_woundReceived` and `ace_medical_death` do not. For remote units the server can
  read the wound state at once and vitals every 10 to 19 s; not the wound's shooter and ammo, and
  not `lastInstigator`. The kill's killer: `EntityKilled` (or `ace_killed`) is right with ACE for
  remote victims too, so `ace.death` can take its instigator from `ace_killed` on the server
  (design 6.5's "the engine names nobody" holds only for `#scripted` deaths).
- **`setGroupOwner`** is slow and partial at first: the men move before the group, `groupOwner`
  can take 3 to 9 s, and calls while a move is pending return false. Probes and tests must check
  the move (here: retried until `groupOwner` and every man's `local` agree).

## Summary lines

### vanilla

```
[cp] PlayerConnected hc yes owner=no case=hcjoin
[cp] MarkerCreated server yes owner=same case=markers
[cp] MarkerCreated serverlocal yes owner=same case=markers
[cp] MarkerCreated hc yes owner=yes case=markers
[cp] MarkerCreated hclocal no owner=yes case=markers
[cp] MarkerUpdated server yes owner=same case=markers
[cp] MarkerUpdated serverlocal yes owner=same case=markers
[cp] MarkerUpdated hc yes owner=yes case=markers
[cp] MarkerUpdated hclocal no owner=yes case=markers
[cp] MarkerDeleted server yes owner=same case=markers
[cp] MarkerDeleted serverlocal yes owner=same case=markers
[cp] MarkerDeleted hc yes owner=yes case=markers
[cp] MarkerDeleted hclocal no owner=yes case=markers
[cp] UnitJoined server yes owner=same case=join_server
[cp] UnitLeft server yes owner=same case=join_server
[cp] LeaderChanged server yes owner=same case=select_server
[cp] LeaderChanged server yes owner=same case=leaderdeath_server
[cp] UnitLeft server yes owner=same case=leaderdeath_server
[cp] Killed server yes owner=same case=leaderdeath_server
[cp] MPKilled server yes owner=same case=leaderdeath_server
[cp] EntityKilled server yes owner=same case=leaderdeath_server
[cp] UnitJoined hc yes owner=yes case=join_hc
[cp] UnitLeft hc yes owner=yes case=join_hc
[cp] UnitJoined hc yes owner=yes case=join_hc_local
[cp] UnitLeft hc yes owner=yes case=join_hc_local
[cp] LeaderChanged hc yes owner=yes case=select_hc
[cp] LeaderChanged hc yes owner=yes case=leaderdeath_hc
[cp] UnitLeft hc yes owner=yes case=leaderdeath_hc
[cp] Killed hc no owner=yes case=leaderdeath_hc
[cp] MPKilled hc yes owner=yes case=leaderdeath_hc
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hc
[cp] UnitJoined hcmade yes owner=yes case=hcmade_join
[cp] UnitLeft hc yes owner=yes case=hcmade_join
[cp] LeaderChanged hcmade yes owner=yes case=leaderdeath_hcmade
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] MPKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] FiredMan hc yes owner=yes case=fire_hc_to_server
[cp] Fired hc yes owner=yes case=fire_hc_to_server
[cp] ProjHitPart hc yes owner=yes case=fire_hc_to_server
[cp] ProjDeleted hc yes owner=yes case=fire_hc_to_server
[cp] Hit server yes owner=same case=fire_hc_to_server
[cp] MPHit server yes owner=same case=fire_hc_to_server
[cp] Killed server yes owner=same case=fire_hc_to_server
[cp] MPKilled server yes owner=same case=fire_hc_to_server
[cp] EntityKilled server yes owner=same case=fire_hc_to_server
[cp] FiredMan server yes owner=same case=fire_server_to_hc
[cp] Fired server yes owner=same case=fire_server_to_hc
[cp] ProjHitPart server yes owner=same case=fire_server_to_hc
[cp] ProjDeleted server yes owner=same case=fire_server_to_hc
[cp] Hit hc no owner=yes case=fire_server_to_hc
[cp] MPHit hc yes owner=yes case=fire_server_to_hc
[cp] Killed hc no owner=yes case=fire_server_to_hc
[cp] MPKilled hc yes owner=yes case=fire_server_to_hc
[cp] EntityKilled hc yes owner=yes case=fire_server_to_hc
[cp] PlayerDisconnected hc yes owner=no case=hcleave
```

### basic

```
[cp] PlayerConnected hc yes owner=no case=hcjoin
[cp] MarkerCreated server yes owner=same case=markers
[cp] MarkerCreated serverlocal yes owner=same case=markers
[cp] MarkerCreated hc yes owner=yes case=markers
[cp] MarkerCreated hclocal no owner=yes case=markers
[cp] MarkerUpdated server yes owner=same case=markers
[cp] MarkerUpdated serverlocal yes owner=same case=markers
[cp] MarkerUpdated hc yes owner=yes case=markers
[cp] MarkerUpdated hclocal no owner=yes case=markers
[cp] MarkerDeleted server yes owner=same case=markers
[cp] MarkerDeleted serverlocal yes owner=same case=markers
[cp] MarkerDeleted hc yes owner=yes case=markers
[cp] MarkerDeleted hclocal no owner=yes case=markers
[cp] UnitJoined server yes owner=same case=join_server
[cp] UnitLeft server yes owner=same case=join_server
[cp] LeaderChanged server yes owner=same case=select_server
[cp] LeaderChanged server yes owner=same case=leaderdeath_server
[cp] UnitLeft server yes owner=same case=leaderdeath_server
[cp] Killed server yes owner=same case=leaderdeath_server
[cp] MPKilled server yes owner=same case=leaderdeath_server
[cp] EntityKilled server yes owner=same case=leaderdeath_server
[cp] UnitJoined hc yes owner=yes case=join_hc
[cp] UnitLeft hc yes owner=yes case=join_hc
[cp] UnitJoined hc yes owner=yes case=join_hc_local
[cp] UnitLeft hc yes owner=yes case=join_hc_local
[cp] LeaderChanged hc yes owner=yes case=select_hc
[cp] LeaderChanged hc yes owner=yes case=leaderdeath_hc
[cp] UnitLeft hc yes owner=yes case=leaderdeath_hc
[cp] Killed hc no owner=yes case=leaderdeath_hc
[cp] MPKilled hc yes owner=yes case=leaderdeath_hc
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hc
[cp] UnitJoined hcmade yes owner=yes case=hcmade_join
[cp] UnitLeft hc yes owner=yes case=hcmade_join
[cp] LeaderChanged hcmade yes owner=yes case=leaderdeath_hcmade
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] MPKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] FiredMan hc yes owner=yes case=fire_hc_to_server
[cp] Fired hc yes owner=yes case=fire_hc_to_server
[cp] ProjHitPart hc yes owner=yes case=fire_hc_to_server
[cp] ProjDeleted hc yes owner=yes case=fire_hc_to_server
[cp] Hit server yes owner=same case=fire_hc_to_server
[cp] MPHit server yes owner=same case=fire_hc_to_server
[cp] Killed server yes owner=same case=fire_hc_to_server
[cp] MPKilled server yes owner=same case=fire_hc_to_server
[cp] EntityKilled server yes owner=same case=fire_hc_to_server
[cp] ace_medical_woundReceived server yes owner=same case=fire_hc_to_server
[cp] ace_killed server yes owner=same case=fire_hc_to_server
[cp] ace_medical_death server yes owner=same case=fire_hc_to_server
[cp] FiredMan server yes owner=same case=fire_server_to_hc
[cp] Fired server yes owner=same case=fire_server_to_hc
[cp] ProjHitPart server yes owner=same case=fire_server_to_hc
[cp] ProjDeleted server yes owner=same case=fire_server_to_hc
[cp] Hit hc no owner=yes case=fire_server_to_hc
[cp] MPHit hc yes owner=yes case=fire_server_to_hc
[cp] Killed hc no owner=yes case=fire_server_to_hc
[cp] MPKilled hc yes owner=yes case=fire_server_to_hc
[cp] EntityKilled hc yes owner=yes case=fire_server_to_hc
[cp] ace_medical_woundReceived hc no owner=yes case=fire_server_to_hc
[cp] ace_killed hc yes owner=yes case=fire_server_to_hc
[cp] ace_medical_death hc no owner=yes case=fire_server_to_hc
[cp] ace_medical_woundReceived hc no owner=yes case=acewound_hc
[cp] Hit hc no owner=no case=acewound_hc
[cp] MPHit hc no owner=no case=acewound_hc
[cp] EntityKilled hc yes owner=yes case=acekill_hc
[cp] Killed hc no owner=yes case=acekill_hc
[cp] MPKilled hc yes owner=yes case=acekill_hc
[cp] ace_killed hc yes owner=yes case=acekill_hc
[cp] ace_medical_death hc no owner=yes case=acekill_hc
[cp] ace_medical_woundReceived server yes owner=same case=acewound_server
[cp] Hit server no owner=same case=acewound_server
[cp] MPHit server no owner=same case=acewound_server
[cp] EntityKilled server yes owner=same case=acekill_server
[cp] Killed server yes owner=same case=acekill_server
[cp] MPKilled server yes owner=same case=acekill_server
[cp] ace_killed server yes owner=same case=acekill_server
[cp] ace_medical_death server yes owner=same case=acekill_server
[cp] PlayerDisconnected hc yes owner=no case=hcleave
```

### advanced

```
[cp] PlayerConnected hc yes owner=no case=hcjoin
[cp] MarkerCreated server yes owner=same case=markers
[cp] MarkerCreated serverlocal yes owner=same case=markers
[cp] MarkerCreated hc yes owner=yes case=markers
[cp] MarkerCreated hclocal no owner=yes case=markers
[cp] MarkerUpdated server yes owner=same case=markers
[cp] MarkerUpdated serverlocal yes owner=same case=markers
[cp] MarkerUpdated hc yes owner=yes case=markers
[cp] MarkerUpdated hclocal no owner=yes case=markers
[cp] MarkerDeleted server yes owner=same case=markers
[cp] MarkerDeleted serverlocal yes owner=same case=markers
[cp] MarkerDeleted hc yes owner=yes case=markers
[cp] MarkerDeleted hclocal no owner=yes case=markers
[cp] UnitJoined server yes owner=same case=join_server
[cp] UnitLeft server yes owner=same case=join_server
[cp] LeaderChanged server yes owner=same case=select_server
[cp] LeaderChanged server yes owner=same case=leaderdeath_server
[cp] UnitLeft server yes owner=same case=leaderdeath_server
[cp] Killed server yes owner=same case=leaderdeath_server
[cp] MPKilled server yes owner=same case=leaderdeath_server
[cp] EntityKilled server yes owner=same case=leaderdeath_server
[cp] UnitJoined hc yes owner=yes case=join_hc
[cp] UnitLeft hc yes owner=yes case=join_hc
[cp] UnitJoined hc yes owner=yes case=join_hc_local
[cp] UnitLeft hc yes owner=yes case=join_hc_local
[cp] LeaderChanged hc yes owner=yes case=select_hc
[cp] LeaderChanged hc yes owner=yes case=leaderdeath_hc
[cp] UnitLeft hc yes owner=yes case=leaderdeath_hc
[cp] Killed hc no owner=yes case=leaderdeath_hc
[cp] MPKilled hc yes owner=yes case=leaderdeath_hc
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hc
[cp] UnitJoined hcmade yes owner=yes case=hcmade_join
[cp] UnitLeft hc yes owner=yes case=hcmade_join
[cp] LeaderChanged hcmade yes owner=yes case=leaderdeath_hcmade
[cp] EntityKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] MPKilled hc yes owner=yes case=leaderdeath_hcmade
[cp] FiredMan hc yes owner=yes case=fire_hc_to_server
[cp] Fired hc yes owner=yes case=fire_hc_to_server
[cp] ProjHitPart hc yes owner=yes case=fire_hc_to_server
[cp] ProjDeleted hc yes owner=yes case=fire_hc_to_server
[cp] Hit server yes owner=same case=fire_hc_to_server
[cp] MPHit server yes owner=same case=fire_hc_to_server
[cp] Killed server yes owner=same case=fire_hc_to_server
[cp] MPKilled server yes owner=same case=fire_hc_to_server
[cp] EntityKilled server yes owner=same case=fire_hc_to_server
[cp] ace_medical_woundReceived server yes owner=same case=fire_hc_to_server
[cp] ace_killed server yes owner=same case=fire_hc_to_server
[cp] ace_medical_death server yes owner=same case=fire_hc_to_server
[cp] FiredMan server yes owner=same case=fire_server_to_hc
[cp] Fired server yes owner=same case=fire_server_to_hc
[cp] ProjHitPart server yes owner=same case=fire_server_to_hc
[cp] ProjDeleted server yes owner=same case=fire_server_to_hc
[cp] Hit hc no owner=yes case=fire_server_to_hc
[cp] MPHit hc yes owner=yes case=fire_server_to_hc
[cp] Killed hc no owner=yes case=fire_server_to_hc
[cp] MPKilled hc yes owner=yes case=fire_server_to_hc
[cp] EntityKilled hc yes owner=yes case=fire_server_to_hc
[cp] ace_medical_woundReceived hc no owner=yes case=fire_server_to_hc
[cp] ace_killed hc yes owner=yes case=fire_server_to_hc
[cp] ace_medical_death hc no owner=yes case=fire_server_to_hc
[cp] ace_medical_woundReceived hc no owner=yes case=acewound_hc
[cp] Hit hc no owner=no case=acewound_hc
[cp] MPHit hc no owner=no case=acewound_hc
[cp] EntityKilled hc yes owner=yes case=acekill_hc
[cp] Killed hc no owner=yes case=acekill_hc
[cp] MPKilled hc yes owner=yes case=acekill_hc
[cp] ace_killed hc yes owner=yes case=acekill_hc
[cp] ace_medical_death hc no owner=yes case=acekill_hc
[cp] ace_medical_woundReceived server yes owner=same case=acewound_server
[cp] Hit server no owner=same case=acewound_server
[cp] MPHit server no owner=same case=acewound_server
[cp] EntityKilled server yes owner=same case=acekill_server
[cp] Killed server yes owner=same case=acekill_server
[cp] MPKilled server yes owner=same case=acekill_server
[cp] ace_killed server yes owner=same case=acekill_server
[cp] ace_medical_death server yes owner=same case=acekill_server
[cp] PlayerDisconnected hc yes owner=no case=hcleave
```

### player

Pending: the manual pass.
