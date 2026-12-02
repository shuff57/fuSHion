# fuSHion UX council

Each item locked by the owner must keep the property it protects. Recapture the approved scenes before closing a later phase. This grade-only run establishes a baseline and has no locks.

## Panel

Two independent DeepSeek V4.1 Flash reviews through Ollama Cloud at high effort. Both reviewers saw the same images.

## Baseline

Retrospective grade of the running build from before the brief slicer handoff polish. The shots came from one pre-fix executable in a 1440 × 1050 Xvfb display with a scratch HOME and a fresh session seeded with the Leaf Sprout cartoon. This was a local build from a dirty checkout, with no matching standalone commit recorded. All four scenes are idle, so responsiveness during a job was unobserved. The post-fix UI was not graded.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | - | 6.2 | 6.0 | 6.1 | Fitts 5.0: (design) The primary action is about 26 px tall and the tabs and nav chips about 24-27 px, so every click in the main flow needs more pointer precision than desktop software normally asks for. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | - | 5.4 | 5.5 | 5.5 | Cognitive Load 5.0: (design) The rail exposes AI providers and internals (Claude API (your key), Codex: GPT Sol (your ChatGPT subscription), codex CLI not found on PATH, run 'fusion sync' for LDraw parts) that a first-time user must decode before pressing the main button. |
| C, familiar patterns and forgiving input | Jakob, Postel | - | 5.2 | 5.5 | 5.3 | Postel 5.0: (design) The blocked option reports 'codex CLI not found on PATH', which names a technical condition rather than the problem and its fix in plain words. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | - | 4.4 | 5.5 | 5.0 | Goal-Gradient 4.0: (instructions) The five steps are a flat unnumbered list with no check marks or 'step 2 of 5', so a user partway through the kit cannot see how much is left. |

| Phase | Law | Judge 1 | Judge 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 6.0 | 6.0 |
| A | Proximity | 7.0 | 6.0 |
| A | Von Restorff | 7.0 | 6.0 |
| A | Fitts | 5.0 | 5.0 |
| B | Cognitive Load | 5.0 | 5.0 |
| B | Hick | 6.0 | 6.0 |
| B | Miller | 5.0 | 5.0 |
| B | Serial Position | 7.0 | 8.0 |
| B | Tesler | 5.0 | 6.0 |
| C | Jakob | 5.0 | 6.0 |
| C | Postel | 5.0 | 5.0 |
| D | Doherty | no score | no score |
| D | Goal-Gradient | 4.0 | 4.0 |
| D | Zeigarnik | 5.0 | 7.0 |
| D | Peak-End | 4.0 | 6.0 |

## Scenes

| ID | Screen and state |
|---|---|
| design | Design tab with the cartoon and R05 preview |
| assembly | Assembly tab on the recognized R05 kit |
| plate | Build plate with filament choices and slicer actions |
| instructions | Instructions and fit-test downloads |

## Builder notes

- Baseline captures and both raw judge scorecards are in `/tmp/fushion-council-baseline.3Txy3C`.
- Grade-only. No UI code was changed during this run.

## Round 1 · Layout and navigation

Two independent DeepSeek V4.1 Flash grades at high effort. Captures: `../ux-captures/phase-a-r1/`. Idle screenshots only. The archived baseline images became unavailable, so the comparison uses recorded scores without a pixel diff.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 6.1 | 5.6 | 6.4 | 6.0 | Fitts 5.5: (plate) The only primary on the busiest screen sits at y 750 in the bottom-left corner, roughly 500 px from the plate preview it acts on, while the eye finishes on the plate at the right. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 5.5 | 4.7 | 5.3 | 5.0 | Cognitive Load 4.0: (instructions) Every step is written in part codes the user has never seen mapped to an object (B01 through B12, B04-A and B04-C, B08-A and B08-C, B11-A and B11-C, B10-B) alongside stud pitches and the swap-map parts list, so the assembly page is unreadable to the audience it is for. |
| C, familiar patterns and forgiving input | Jakob, Postel | 5.3 | 5.0 | 6.0 | 5.5 | Postel 5.0: (design) The rejection describes a missing binary on a search path rather than what the user lost and how to get it back. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 5.0 | 4.1 | 4.2 | 4.2 | Goal-Gradient 3.5: (instructions) Five steps are unnumbered with no done ticks and no step counter, so an assembler has no sense of place or progress. |

## Round 2 · Simplify choices

Two independent DeepSeek V4.1 Flash grades at high effort. Four idle captures in `../ux-captures/phase-b-r2/`.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 6.0 | 6.0 | 6.0 | 6.0 | Aesthetic-Usability 6.0: (design) A bare lower-case 'session' word sits beside the 'Session' pill, reading as a stray duplicate label with no meaning of its own. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 5.0 | 6.2 | 5.0 | 5.6 | Cognitive Load 5.0: (design) A whole chat pane and composer sit in the rail beside the picture job and the 'Review the kit' action, so the screen asks the user to hold two unrelated jobs at once. |
| C, familiar patterns and forgiving input | Jakob, Postel | 5.5 | 6.5 | 5.0 | 5.8 | Jakob 5.5: (plate) Each colour row is a swatch, a name and a dropdown with no checkbox or chosen marker, so it is unclear whether a colour is included in the print or just offered. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 4.2 | 4.5 | 4.0 | 4.2 | Goal-Gradient 4.0: (design) The tabs look identical whichever stages are finished, so returning to a kit gives no read of what is done and what is left. |

## Round 3 · Progress and completion

Two independent high-effort DeepSeek V4.1 Flash grades. Scores use the same four idle tabs as prior rounds. Separate captures verify checklist completion and persistence after reopening. Save dialogs, live slicer launch and job latency were outside this round.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 6.1 | 7.0 | 7.4 | 7.2 | Fitts 6.5: (instructions) The circles that mark a stage done are only about 27 px across and Settings is about 26 px tall, both under the 32 px desktop target. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 5.5 | 6.8 | 6.6 | 6.7 | Cognitive Load 6.0: (instructions) Every step carries raw part codes such as rows B01 to B12 and arms B04-A and B04-C in the main UI, which the user must read or learn to skip. |
| C, familiar patterns and forgiving input | Jakob, Postel | 5.3 | 6.5 | 6.8 | 6.7 | Jakob 6.5: (instructions) Five independent steps use a circular control that users read as a single-select radio group rather than square checkboxes. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 5.0 | 6.4 | 5.8 | 6.1 | Doherty 4.0: (assembly) The only job-state signal is a static phrase with no stage, elapsed time or Stop, so a long export would look identical to a finished one. |

| Phase | Law | Judge 1 | Judge 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 7.0 | 8.0 |
| A | Proximity | 7.0 | 8.0 |
| A | Von Restorff | 7.0 | no score |
| A | Fitts | 7.0 | 6.0 |
| B | Cognitive Load | 6.0 | no score |
| B | Hick | 7.0 | 6.0 |
| B | Miller | 7.0 | 7.0 |
| B | Serial Position | 8.0 | no score |
| B | Tesler | 8.0 | 7.0 |
| C | Jakob | 6.0 | 7.0 |
| C | Postel | 7.0 | 6.0 |
| D | Doherty | no score | 4.0 |
| D | Goal-Gradient | 7.0 | 6.0 |
| D | Zeigarnik | 7.0 | 7.0 |
| D | Peak-End | 6.0 | 5.0 |

## Round 4 · Click targets, instructions and build feedback

2026-11-30. Built from `c64654a` plus the shared working tree changes. Two independent high-effort DeepSeek V4.1 Flash grades via Ollama Cloud, using the same four idle scenes as Round 3. The start column holds the Round 3 means. Captures and the capture script are in `../ux-captures/phase-abcd-r4/`.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 7.2 | 6.5 | 5.0 | 5.8 | Fitts 5.0. The Build plate filament selectors are smaller than the 32 px sidebar actions. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 6.7 | 6.0 | 6.0 | 6.0 | Cognitive Load 5.0. A build duration remains in the header across tabs once the files are ready. |
| C, familiar patterns and forgiving input | Jakob, Postel | 6.7 | 7.0 | 5.8 | 6.4 | Jakob 6.5. Save & open in slicer is amber even when disabled. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 6.1 | 6.0 | 5.5 | 5.8 | Zeigarnik 5.2. “Saved with this session” leaves the return behavior unclear to the judges. |

| Phase | Law | Judge 1 | Judge 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 6.0 | 5.0 |
| A | Proximity | 8.0 | 5.0 |
| A | Von Restorff | 6.0 | 7.0 |
| A | Fitts | 6.0 | 4.0 |
| B | Cognitive Load | 5.0 | 5.0 |
| B | Hick | 5.0 | 6.0 |
| B | Miller | 8.0 | 7.0 |
| B | Serial Position | 7.0 | 7.0 |
| B | Tesler | 5.0 | 7.0 |
| C | Jakob | 7.0 | 6.0 |
| C | Postel | 7.0 | 6.0 |
| D | Doherty | 6.0 | 6.0 |
| D | Goal-Gradient | 8.0 | 7.0 |
| D | Zeigarnik | 5.5 | 5.0 |
| D | Peak-End | 5.5 | no score |

All four means fell. A and D tied at 5.8 on the displayed scale. Build plate shows “Ready to print” alongside a disabled amber slicer action and three unselected filament fields. “Save 3MF…” remains available in the captured state.

The four scored views are idle. Supplemental captures show a real scale rebuild in progress and finishing in 0.8 s, the full-width checklist rows responding to clicks, and the finished checklist surviving a reopen. The visible checkbox mark sits within the larger row target. The captured “None chosen yet” slicer state shows the result in the test environment. The application implements slicer discovery. Live slicer handoff and screen-reader output remain unverified. These separate checks leave the panel's scores as submitted.

Workspace build passed. The fuSHion and sf-core test suites passed 32 tests. Round 4 added no phase locks.

## Round 5 · Stable workspace and build plate setup

2026-11-30. Built from `c64654a` plus the shared working tree changes. Two independent high-effort DeepSeek V4.1 Flash grades via Ollama Cloud, using the same four idle scenes as Rounds 3 and 4. The start column holds the Round 4 means. Captures, methods and limits are in `../ux-captures/phase-abcd-r5/`.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 5.8 | 6.2 | 6.8 | 6.5 | Von Restorff 6.0. The amber checklist count competes with Save print kit on Instructions. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 6.0 | 6.6 | 6.6 | 6.6 | Cognitive Load 5.0. Three rows repeat “Model color (no spool)” and rely on the user knowing what a spool is. |
| C, familiar patterns and forgiving input | Jakob, Postel | 6.4 | 6.7 | 6.2 | 6.5 | Postel 6.0. One judge read the Build plate import instruction as a restriction on editing scale inside fuSHion. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 5.8 | 5.8 | 6.0 | 5.9 | Peak-End 5.8. The captured idle Instructions screen shows zero of five done. The judges saw no save confirmation or completed checklist. |

| Phase | Law | Judge 1 | Judge 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 5.5 | 7.0 |
| A | Proximity | 6.5 | 6.0 |
| A | Von Restorff | 6.0 | 6.0 |
| A | Fitts | 6.5 | 7.0 |
| B | Cognitive Load | 5.0 | 5.0 |
| B | Hick | 7.0 | 7.0 |
| B | Miller | 7.0 | 6.0 |
| B | Serial Position | 7.0 | 8.0 |
| B | Tesler | 7.0 | 7.0 |
| C | Jakob | 7.0 | 7.0 |
| C | Postel | 6.0 | 6.0 |
| D | Doherty | no score | no score |
| D | Goal-Gradient | 7.0 | 5.0 |
| D | Zeigarnik | 6.0 | 6.0 |
| D | Peak-End | 5.5 | 6.0 |

All four means rose from Round 4. All four remain below Round 3. Phase D is lowest at 5.9. Both judges scored responsiveness as unobserved because the comparable screens are idle.

Capture review clarified several observations. The workspace header shows Leaf Sprout R05 across all four tabs. The resting ready chip is green. “Import at 100%” refers to the export already containing the chosen scale. The label still caused one judge to confuse the slicer's import scale with the app's scale field. Scores are preserved as submitted.

The sidebar divider aligns across tabs. The Build plate uses model colors by default, lets the user pick an optional filament for each color, and offers Save 3MF when no slicer is configured. Separate captures show a filament selection recoloring the model, a scale rebuild, and the completed checklist surviving reopening. A stand-in executable verified the configured-slicer button state. The native save dialog could not be exercised under the capture environment, so save confirmation and real slicer launch remain unverified.

The fuSHion build passed. The fuSHion and sf-core test suites passed 32 tests. Round 5 added no phase locks.

## Round 6 · OrcaSlicer references and completion feedback

2026-11-30. Two independent high-effort DeepSeek V4.1 Flash grades via Ollama Cloud. The four idle scenes were pixel-identical to a fresh capture from the final binary. Start values are the Round 5 means.

| Phase | Laws | Start | Judge 1 | Judge 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 6.5 | 7.1 | 7.0 | 7.0 | Fitts 6.8: (instructions) The tick action is a small square at the row's left plus a tiny 'Tick' word at the far right, roughly 700 px apart, while the whole row is the real target. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 6.6 | 7.3 | 7.2 | 7.2 | Cognitive Load 6.0: (design) The same progress is encoded three times as five unlabeled dots, 'Assembly 0/5' and 'Print files ready', so the user has to work out which one is real. |
| C, familiar patterns and forgiving input | Jakob, Postel | 6.5 | 6.9 | 6.5 | 6.7 | Jakob 6.8: (design) This is custom app navigation drawn as two rounded buttons with the active one highlighted like a control, so it matches no familiar tab, menu or file-library pattern. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 5.9 | 7.3 | 6.9 | 7.1 | Peak-End 6.0: (instructions) Nothing says what happens once the fifth tick is set, so the batch has no stated result and the finish is left to be inferred. |

| Phase | Law | Judge 1 | Judge 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 7.0 | 7.0 |
| A | Proximity | 7.5 | 7.0 |
| A | Von Restorff | 7.0 | 8.0 |
| A | Fitts | 7.5 | 6.0 |
| B | Cognitive Load | no score | 6.0 |
| B | Hick | 7.5 | 7.5 |
| B | Miller | 7.5 | 7.5 |
| B | Serial Position | no score | 8.0 |
| B | Tesler | 8.5 | 8.0 |
| C | Jakob | 7.0 | 6.5 |
| C | Postel | no score | no score |
| D | Doherty | no score | no score |
| D | Goal-Gradient | 8.0 | 7.0 |
| D | Zeigarnik | 7.5 | 7.0 |
| D | Peak-End | no score | 6.0 |

Every phase gained ground over Round 5. Progress and completion gained the most, from 5.9 to 7.1. Familiar patterns is now the lowest phase at 6.7. Both judges marked responsiveness and forgiving input as unobserved on the idle screenshots. The checklist completion depends on clicking the stages. The separate completion captures show the result and persistence.

Native save and import into actual OrcaSlicer were exercised in a scratch profile. OrcaSlicer flagged a floating leaf region in Preview and prime tower proximity on the multicolor handoff. The panel scores assess the app workflow. The warnings are about print setup and geometry.

[OrcaSlicer reference captures](../../ux-captures/orcaslicer-reference/README.md) · [Round 6 verification](../../ux-captures/phase-abcd-r6/README.md)

---

# Run 2026-12-01 · Phases A→D with a new panel

**The rule:** each locked item below was scored and kept on purpose. Do not undo, move back or re-expand any of them unless the owner says so. A fix that has to touch one keeps the property it protects (in square brackets).

## Panel

- `claudeAgent_claude_proxy:claude-opus-5-5 @high` (Opus)
- `codex:gpt-6.2-sol @high` (GPT Sol)

A new panel and a new scene set: these scores do not compare with the DeepSeek rounds above. Target 8.0 per phase (or a plateau, or three fix rounds).

- 2026-12-01, from Phase A round 6: GPT Sol hit its ChatGPT usage limit (resets 2026-12-05 10:09). Owner decision: two independent Opus delegates (`claude-opus-5-5 @high`) until it resets. Round 6 and later scores are from this panel and do not compare directly with rounds 0-5.

## Scorecard (this run)

| Phase | Start | Opus | GPT Sol | Mean | Date | Commit |
|---|---|---|---|---|---|---|
| A, layout (rounds 0-2, plateau) | 4.95 | 5.6 | 6.4 | 6.0 | 2026-12-01 | fd7691c |
| A, extra rounds 3-6 (20 scenes, both sizes) | 6.0 | 7.3 (r6) | Opus #2 7.2 (r6) | 7.25 | 2026-12-01 | see git log "UX council Phase A, rounds 3-6" |
| B, decisions and memory (rounds 0-2, plateau; two Opus) | 5.85 | 6.6 | Opus #2 6.6 | 6.6 | 2026-12-01 | see git log "UX council Phase B" |
| C, familiar patterns and forgiving input (rounds 0-2, plateau; two Opus) | 2.7 | 8.1 | Opus #2 7.6 | 7.85 | 2026-12-01 | see git log "UX council Phase C" |
| D, time, progress and the end (rounds 0-3 + regression fix; two Opus) | 4.2 | 7.8 | Opus #2 7.8 | 7.8 | 2026-12-01 | see git log "UX council Phase D" |

## Final scorecard (2026-12-01, all four phases graded together on the final build)

Panel: two Opus graders (`claude-opus-5-5 @high`), grade-all mode, 53 scenes (A01-A20, B01-B08, C01-C13, D01-D12), captures `d4/`, commit c1d816e.

| Phase | Laws | Start | Opus 1 | Opus 2 | Mean | Weakest law: top gap |
|---|---|---|---|---|---|---|
| A, perception and layout | Aesthetic-Usability, Proximity, Von Restorff, Fitts | 4.95* | 6.8 | 7.5 | 7.2 | Proximity 6.0: (B08) the filament brand picker opens about 1100-1300 px from its Brands… button. |
| B, decisions and memory | Cognitive Load, Hick, Miller, Serial Position, Tesler | 5.85 | 7.2 | 7.3 | 7.2 | Cognitive Load 6.5: (B07) printed-part tiles are labelled with internal codes (B001…). |
| C, familiar patterns and forgiving input | Jakob, Postel | 2.7 | 7.5 | 7.6 | 7.5 | Jakob 7.0: (B03) the File menu lacks Export…, Settings…, Recent and Quit. |
| D, time, progress and the end | Doherty, Goal-Gradient, Zeigarnik, Peak-End | 4.2 | 7.9 | 7.8 | 7.8 | Zeigarnik 7.5: (B04) the user's own models aren't listed in Saved models. |

\* Phase A's start (4.95) was graded by Opus + GPT Sol before the panel changed to two Opus; it does not compare directly. B, C and D starts are this panel's round 0.

| Phase | Law | Opus 1 | Opus 2 |
|---|---|---|---|
| A | Aesthetic-Usability | 6 | 7 |
| A | Proximity | 6 | 6 |
| A | Von Restorff | 8 | 8 |
| A | Fitts | 7 | 7 |
| B | Cognitive Load | 6 | 7 |
| B | Hick | 8 | 8 |
| B | Miller | 7 | 7 |
| B | Serial Position | 7 | 7 |
| B | Tesler | 8 | 8 |
| C | Jakob | 7 | 7 |
| C | Postel | 8 | 8 |
| D | Doherty | 8 | 8 |
| D | Goal-Gradient | 9 | 8 |
| D | Zeigarnik | 8 | 7 |
| D | Peak-End | 7 | 8 |

Lowest: phases A and B (7.2). The next run starts with Phase A. Both graders named: the build-settings row clipped under Change… on every free-design screen; the brand picker far from its button; half-cut Edit buttons above More below; part codes on the part tiles; a thin File menu; errors repeated in three or four places.

## Phase A: locked (owner approved 2026-12-01)

1. One amber main button per state. Free design: **Open picture…** (no picture) → **Set up a designer…** (picture, no designer) → **Build printable bricks** → **Export to folder…** (after a build; the build button becomes a plain "Rebuild from the picture"). Kit: Review the kit, Open build plate, Save 3MF…, Save print kit…. (`gui/design.rs`, `gui/report.rs`, `gui/leaf_sprout.rs`) [one obvious next step]
2. Selected toggles and chips are a neutral fill with amber text (`apply_theme` `selection.bg_fill`); the active kit tab is a raised neutral with an amber underline (`leaf_sprout.rs` `tab`). Solid amber is only the main button. [the main action stands out]
3. 32 px click targets: global `interact_size.y = 32`, the free-design viewer toolbar Iso/Front/Right/Top/Fit/Edges (`edit.rs`), Edit toggles, Open/Paste picture, Settings controls. [desktop-size targets]
4. Build plate: Slicer + Save 3MF follow the colour list, pinned to the rail's bottom only when the setup does not fit (`plate_actions`, `actions_pinned`); one scroll area, solid scrollbars (`ScrollStyle::solid`). [Save is always in reach, no dead gap]
5. Export pinned to the bottom of the report column (`report_panel`). [the next step stays visible after a build]
6. Settings is a centred `egui::Modal` over a dimmed window with an amber Done; the API key and Effort sit under the Claude API option (`api_options`). [nothing hidden behind it; options next to what they change]
7. Report rows put the value right after a fixed label column (`kv`); no dead Build/Export button when there is nothing to act on, a one-line next step instead. [less to decode]

### Phase A rounds 3-6: scores

| Round | Opus | Second member | Mean | Note |
|---|---|---|---|---|
| 3 | 6.5 | GPT Sol 8.1 | 7.3 | first attempt void (A18 click missed); regraded |
| 4 | 7.0 | GPT Sol 8.0 | 7.5 | |
| 5 | 7.0 | GPT Sol 6.8 | 6.9 | regressions introduced by this round |
| 6 | 7.3 | Opus #2 7.2 | 7.25 | GPT Sol at its usage limit; owner chose two Opus; Opus alone: 7.0 → 7.3 |

## Phase A: locked, rounds 3-6 (owner approved 2026-12-01: "lock the better of rounds 4 and 6")

8. One top bar on every screen: a kit's title, its four tabs and its progress share the bar with File and Saved models (the menu was "Session" until Phase C); no second header row (`top_bar`). [same frame everywhere]
9. Readable text: Small 12 px, Body and Button 14 px, `weak_text_color` grey 156. [readable at a glance]
10. Full-width buttons have centred labels (`left_text("").right_text("")`, `wide`). [buttons read as buttons]
11. A build-settings row ("N parts · H mm tall · printed bricks" + Change…) sits directly above the build button. [settings next to the action they affect]
12. The next checklist stage has a brighter outline and a "Next" tag; "0 of 5 done" sits beside its label; the checklist is a centred column. [you can see where you are]
13. Export opens a centred "Check before you export" modal over a dimmed window: two equal frames, Back, amber Export to folder…. [the last step is clear]
14. Each filament swatch sits in its dropdown's row; colour counts sit next to their names; Edit appears only with a model; swatches have a light outline. [labels next to values]
15. Brands…, Spools and the scale stepper (− value +) are 32 px; links are neutral and underlined; the parts bar is grey. [amber only on the main button; desktop-size targets]
16. Settings fits the window: a Parts label on the first slider, Done in an amber footer, every designer option selectable with its help line indented under it; the API key and Effort appear under Claude API once it is chosen (keeps lock 6). [Done where the pointer ends; options next to what they change]
17. The fit-test save buttons live inside the step-1 card (only there; clicking them does not tick the step). [the files sit where the step needs them]
18. Where the report continues, a 32 px "More below" strip of its own (drawn chevron) sits above the pinned Export and scrolls the report. [a cut list reads as more, not broken]

## Phase B: locked (owner approved 2026-12-01: "Approve, lock and commit")

Rounds: 5.85 → 6.35 → 6.6 (two Opus graders; plateau). Scenes A01-A20 plus B01-B08.

B1. Designer setup is fixed where it blocks: with a picture and no designer, the amber **Set up a designer…** opens a focused window; each option has How to install and Check again; the first working designer is picked automatically; nothing uninstalled shows selected; once one works the footer becomes **Build printable bricks** (`designer_window`, `pick_working_designer`). [setup fixed where it blocks]
B2. A blocked action shows a one-line reason in its place ("Building needs a designer: set one up above."), never a dead button. [a blocked action says why]
B3. Settings: Parts first; the designer section comes first while none works; curves, preview-only and view preview sit under a closed **Advanced**; Effort appears only once an API key works, as Faster / Balanced / Best (`settings_body`, `api_options`). [few choices up front]
B4. Plain words: the kit is "Leaf Sprout" (revision on hover), plain Export text, "Checklist N/5", match words ("exact match", "rough match"), colour credit on hover; no swap map, no empty Recent, no simplified-shapes notice; the spool list is replaced by the filament line under each colour. [nothing to decode]
B5. The report comes first, then Edit; "N parts (up to M)"; size in mm (studs on hover); Slopes only for LEGO builds (`report.rs`). [result first]
B6. Build plate: Save comes first with "Print the two fit tests first: Instructions, step 1."; the slicer is a small line after it (`plate_actions`). [main action first]
B7. Instructions step 3 holds "Show part codes" in its own card (`codes_open`). [shown where needed]

## Phase C: locked (owner approved 2026-12-01: "Approve, lock and commit")

Rounds: 2.7 → 7.6 → 7.85 (two Opus graders; plateau). Scenes C01-C13 with A01, A02, A04, A07, A08, B01, B02, B05 for context. Captures: `c2/` (`shots/f846a43f`).

Real defects found on the way: eframe was built without `clipboard` and `links` (pasting into any text box and every hyperlink did nothing); egui turns Ctrl+V into a paste event, so the app's own Ctrl+V picture paste never fired; the editor's Esc handler swallowed Esc before Settings could see it.

C1. Paste works everywhere: Ctrl+V outside a text box pastes a picture (image data, or a copied file path); text boxes take pasted text (eframe `clipboard`, `links`). [Jakob: paste works as in other apps]
C2. Pasted text is read as meant (`gui/intake.rs` `read_pasted_text`): a quoted, `file://` or `~/` path opens; a link straight to a picture is downloaded (Download / Open the link offered when that fails); words offer "Use as a note to the designer"; each case has its own message under the drop area. [Postel: each wrong kind of input gets its own way forward]
C3. Files open by content (`load_picture`): misnamed pictures, GIF/BMP/TIFF, SVG (resvg), PDF page 1 (`pdftoppm`), HEIC when a converter exists; anything else gets a message naming the type and its fix, under the drop area, file name only (`unreadable_file_message`). [Postel]
C4. API key (`clean_key`, `check_key`): label, quotes, spaces and line breaks are dropped on paste; a wrong-shaped key stays in the field, masked with Show, with the service it belongs to and a "Get an Anthropic key" link; Enter saves. [Postel: a rejected key is never lost]
C5. Standard keys: Esc or × closes a dialog; Ctrl+N starts a new session (the old one is kept and named); Ctrl+O opens a picture; Ctrl+, opens Settings; Enter or Ctrl+Enter sends; editor keys never act behind a dialog; the File menu shows the shortcuts. [Jakob: standard keys work]
C6. Drop cue: a full-window "Drop to open this picture" with the file types, and the drop area's border lit in neutral. [Jakob: you can see where files go]
C7. File (was Session) and Saved models carry a drawn down chevron; the menu is named File (owner decision). [Jakob: menus look like menus]

## Phase D: locked (owner approved 2026-12-01: "Fix round 3's regressions, then lock")

Rounds: 4.2 → 6.95 → 7.8 → 7.5 (round 3 regressed) → 7.8 after the regression fix (two Opus graders; all three fix rounds used). Scenes D01-D12 with A03, A04, A05, A08, A11. Captures: `d4/` (`shots/44ffb735`).

D1. The design job's card: its three steps (done ones checked, the current one spinning with "Now", the rest hollow circles), the time so far, a time-left range that shrinks and says "taking longer than usual" after 10 minutes, and Stop (Esc too). The build button gives way to it while it runs (`job_card`). [Doherty: a long job never looks frozen and can be stopped]
D2. A stop is calm ("Stopped. Your picture is kept; press Build printable bricks when you're ready.") and real: it ends the designer process or the print-file workers (`sf_agent::jobs`). [Peak-End: a stop reads calm, not as a failure]
D3. A top-bar chip on every screen names the running job, its step and time ("Owl · designing, step 1 of 3 · 1:42"), spinner inside, a chevron, and goes back to it (`job_chip`). [Doherty: a job's state shows from anywhere]
D4. Export progress: its three outputs each with a state, "N of M parts", a time-left range from its own pace, and Stop; the report's next-step line follows the export (running, failed, done). [Goal-Gradient: progress counted as done]
D5. Finishes: "Owl is built: N parts in m:ss. Next: export it."; "Exported to ~/Documents/Owl" with one amber "Open the folder"; the kit's save "Saved … in Documents" with one amber "Next: test the fit (Instructions, step 1)" and a plain "Save again…". Check marks are drawn (`done_label`). [Peak-End: one clear finish, one next step]
D6. Errors in plain words (`gui/plain.rs`): one sentence and its fix, the raw text under Details. A usage limit is calm, said once, says when the designer is free again, makes "Choose another designer…" the amber step and offers no retry that cannot work. A read-only folder gets "Choose another folder…" as the only way on. [Peak-End: no raw technical text at the end]
D7. Unfinished work: a restart picks up the last session ("Picked up where you left off…"); unbuilt work is named from its picture ("Owl · picture not built yet"); a "Your last build" card shows that model's parts, age and export state with an Open button. [Zeigarnik: unfinished work is easy to find and resume]
D8. A kit scale change is confirmed once its files are rewritten ("Scaled to 105%: files rewritten. Save the 3MF again to use it."), the top bar says "save again" until it is saved, and nothing claims a saved size while files are still being written. [Doherty: every press shows a result]

## Scenes

| ID | Screen and state | How it is reached |
|---|---|---|
| A01 | First run, nothing open | empty session |
| A02 | First run, Settings open | empty session, click Settings |
| A03 | Own picture (owl) opened, nothing built | session with the owl `source.png` only |
| A04 | Owl designed and built by the app | owl-sol-1 session files (model, spec, report, renders) |
| A05 | Leaf Sprout kit, Assembly tab (opens there) | session with the reference cartoon |
| A06 | Kit, Design tab | click Design tab |
| A07 | Kit, Build plate tab | click Build plate tab |
| A08 | Kit, Instructions tab | click Instructions tab |
| A09 | Narrow 1024 × 720, kit Build plate | seeded, 1024 × 720 screen |
| A10 | Narrow 1024 × 720, first run | empty, 1024 × 720 screen |
| A11 | Owl built, Export to folder… pressed (check-before-export dialog) | owl session, click Export |
| A12-A20 | Laptop 1366 × 768 repeats of A01, A02, A03, A04, A05, A06, A07, A08, A11 | same states at 1366 × 768 |
| B01 | Owl picture opened, no designer installed | `owlnew` session |
| B02 | B01 after Set up a designer… | click Set up a designer… |
| B03 | Session menu open | empty session, click Session |
| B04 | Saved models menu open | empty session, click Saved models |
| B05 | Kit Build plate, a filament colour's list open | seeded, Build plate, click a filament |
| B06 | Kit Build plate, filament filter open | seeded, Build plate, click the filter |
| B07 | Owl built, spool list open | owl, More below, click Spools |
| B08 | Owl built, Brands picker open | owl, More below, click Brands… |
| C01-C04 | First run, a file dropped: owl.png, IMG_4127.HEIC (header-only fake), owl-sketch.pdf, owl-logo.svg | `FUSHION_SHOT_DROP=<file>` (the same code path as a real drop) |
| C05 | First run, a file dragged over the window | `FUSHION_SHOT_HOVER=1` |
| C06 | First run, Ctrl+V with image data on the clipboard | `xclip -t image/png`, then Ctrl+V |
| C07-C09 | First run, Paste picture with a web link, a quoted file path, plain words | `xclip` text, click Paste picture |
| C10-C11 | Settings › Claude API: an OpenAI key; an Anthropic-shaped key with label, quotes and a line break; pasted, Save key | fake keys, Ctrl+V into the field |
| C12 | Settings open, then Esc | |
| C13 | Owl built, then Ctrl+N | |
| D01-D03 | Owl picture, Build pressed, 3 s / 30 s / 95 s into the design | `owlslow`: a stand-in `claude` that sleeps |
| D04 | Same job at 100 s, Saved models › Leaf Sprout opened | |
| D05 | Same, Esc pressed at 20 s | |
| D06 | The designer stops at its usage limit | `owlfail`: a stand-in `claude` that answers with a usage-limit error after 4 s |
| D07 | Kit Instructions, stages 1 and 2 ticked | `seeded2` |
| D08 | Owl export to ~/Documents/Owl, 45 s in | `FUSHION_SHOT_SAVE_DIR` stands in for the folder dialog |
| D09 | Kit Build plate, Save 3MF… to ~/Documents | same hook |
| D10 | Owl export to a read-only folder | same hook, `home/USB` mode 555 |
| D11 | App started with no session named; last session an unbuilt owl picture, an older built owl | `reopen` |
| D12 | Kit Build plate, scale + then Apply scale, 2 s later | |

## Choices already decided (don't reopen as new findings)

- Any AI provider can design; the Settings designer list stays. Owner decision.
- Printed builds are the default; LEGO-part builds are the alternative. Owner decision.
- A recognised Leaf Sprout picture opens its finished R05 kit in the four-tab workspace. Owner decision.

## Still open

- (scorecard, S) Build-settings row clipped under Change… on every free-design screen (A01, A03, A04, A10, A14, A15): both graders, top gap of Phase A.
- (scorecard, M) Filament brand picker opens at the top-left, far from Brands…; make it a popover or a centred dialog with Done (B08).
- (scorecard, S) Edit buttons half-cut above the More below strip (A04, B07); ragged wraps in the Colours list.
- (scorecard, M) Part tiles labelled B001…; plain words with the code on hover (B07).
- (scorecard, S) File menu: add Recent, Export…, Settings… Ctrl+, Quit Ctrl+Q (B03); Settings missing on the kit tabs (A07).
- (scorecard, S) A pasted file path doesn't name the work (C08); a 404 still offers Download (C07); guidance shown in error red (C09); drop cue omits PDF (C05).
- (scorecard, M) The user's own models aren't in Saved models (B04); errors repeated in 3-4 places (D06, D10).
- (D, M) The design's first step shows no live activity: the CLI designers report nothing until they finish. Stream their notes (Claude Code `stream-json`) into the conversation and the step line (D03).
- (D, S) Time-left ranges are coarse; the export estimate leaves out the assembly guide; the status bar is stale during an export (D02, D08).
- (D, S) A usage limit can't be queued ("Try again at 7:00 PM") (D06).
- (D, S) The last-build card still calls both models "Owl"; its tag looks like a button; name the button "Open and export the built Owl" (D11).
- (D, S) The kit can't be marked finished; Reset sits on the Next line; Save print kit… doesn't show a saved state (D07).
- (D, S) After a rescale, say which saved 3MF is which size (D12); name the folder, not the device, in a save error and say it once (D10).
- (product, L) Exporting the owl's printed parts takes over 10 minutes at 10 cores and wrote no print file in 10 minutes (CLI `fushion export`); not a layout issue. The UI now counts and can stop it.
- (C, S) HEIC message is five lines with shell commands; one line plus a "Copy install command" button (C02).
- (C, S) A failed link isn't shown for editing; "Download the picture" reads as the action that just failed; status bar blank (C07).
- (C, S) The title stays "Untitled" after a picture opens; take the file name (C01).
- (C, S) Settings reorders (designer moves below Parts) the moment a key is saved (C11).
- (C, S) The wrong-key message runs five lines (C10); the status bar can contradict the rail's error (C09).
- (C, M) Filament dropdowns can't be typed into to search (B05).
- (C, S) The free-design viewer lacks the kit's "Drag to rotate · Scroll to zoom" hint (A04).
- (done) Owner chose 2026-12-01 to rename the "Session" menu to "File" (both graders asked); New session, Open picture…, Open folder… and Recent stay inside it.
- (B, M) Build plate filament tiles are labelled with part codes; 57 tiles ungrouped in the Brands picker (B07, B08).
- (B, S) The owl's Colours list doubles up with the product line under each colour (A04).
- (B, S) "Listed under Colours above" points away from where the user is (B08).
- (B, S) Fit tests live on the Instructions tab while the Build plate tells you to print them first (A07).
- (B, S) The build-settings row clips at 1440 × 1050 first run (A01); "400 to 60 parts" is not explained (A04).
- (M) Kit and free-design viewers are still framed differently (inset panel + hint vs full-bleed pill; kit lacks Edges). Both Opus graders, round 6.
- (S) Status bar missing on the kit's Assembly, Build plate and Instructions tabs.
- (M) Edit tools (Select/Add part/Undo) sit in the report column, far from the viewer.
- (S) Assembly progress chip is 20 px in the far corner; make it 32 px next to the Instructions tab.
- (S) Dialog inner padding about 7 px; rails use 12.
- (S) Rail group gaps barely bigger than in-group gaps; rail header height and right edge vary by tab.
- (S) Save print kit is far from step 2 ("Print the plate"); Part codes row clipped at laptop height.

- (done, lock 8) **Owner asked 2026-12-01: unify the frame.** The kit workspace has a second header row of tabs, a different rail-title position, no right column and a shorter viewer toolbar. Move the four kit tabs into the top bar; same rail title and toolbar on every screen; all four tabs stay.
- (S) Help and status text is 8-9 px low-contrast grey; set a 12 px minimum at 4.5:1.
- (M) Secondary full-width buttons have left-aligned labels and read as text inputs; the 100% scale field reads as a button.
- (S) Disclosure rows (Part codes, Individual fit-test files, Filter filaments, Brands…) are 12-16 px targets.
- (M) Save print kit sits far from checklist steps 1-2 that use its files.
- (S) Report colour counts sit far from their names; filament swatch labels float between dropdowns.
- (S) Radio circles about 1.5:1; checklist progress track nearly invisible; Edit row shows Select active with no model.
- (S) A "Build settings" link beside the build button (part budget and height are only in Settings).

## Builder notes

- Captures: `ux-captures/council-2026-12-01/` (`app.sh` helpers, `round.sh <out>` captures every scene). Xvfb at a fixed size, scratch HOME/XDG dirs, `PATH=/usr/local/bin:/usr/bin:/bin`, one app at a time.
- Keyboard under Xvfb: `start` gives the window X focus once (`xdotool windowfocus`) after it loads; keys then reach winit. `FUSHION_DEBUG_INPUT=1` logs egui input events to stderr. The capture unsets `DBUS_SESSION_BUS_ADDRESS` so no file chooser can open on the real desktop.
- Phase D seeds (`app.sh`): `owlslow` and `owlfail` put a stand-in `claude` on PATH (no real service is called); `seeded2` ticks checklist stages 1-2; `reopen` starts the app with no session named over two seeded sessions. `FUSHION_SHOT_SAVE_DIR` makes save and folder dialogs return that folder.
- Panel prompts are made with `fill_critic.py --reply` for both members; replies are written into `panel/<member>-<phase>-r<N>.jsonl` by the builder.
