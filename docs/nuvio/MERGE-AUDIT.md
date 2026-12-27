# Nuvio Native upstream merge audit — current merge

A fresh `MERGE-AUDIT.md` is written for every upstream merge. The previous audit is appended to
`MERGE-AUDIT-HISTORY.md` under a heading naming its exact commit range and kept there for
reference only. This file records the current merge and the fork work layered on it until the next
audit rotation.

**Audit range:** `1fb66a948` (previous upstream merge point / upstream/main) → `afb4b4750`
(upstream release `v0.11.0`, 2026-12-21): 87 upstream commits, 697 files changed, 92,742
insertions and 17,874 deletions. Worktree branch `merge/upstream-v0.11.0`; resolved from the fork
base with a clean redo (the first merge resolution was discarded). Worktree branch pushed to GitHub; product branch: not yet landed.

## Resolution policy applied

Both sides were taken where they could coexist. The fork wins on branding, app identity, the
in-process PMS shim, Nuvio account/watch-state and the Nuvio Streams picker. Upstream's Plex
Companion, Plex profile/roster/avatar, ProductExtension/Store seam and Płyń rebrand were not wired
into the fork.

Fork behavior preserved through the clean merge:

- **Update checks** read the fork's release manifest and allow only fork GitHub/Pages hosts.
  Parser and allowlist tests cover the fork asset.
- **Subtitle style controls** are per-profile and wired in Settings → Audio & Subtitles and in
  the player's Subtitles → Style menu: Font (`Inter`, `LG Display`, `Arimo`), Edge (`None`,
  `Outline`, `Thick Outline`, `Drop Shadow`, `Outline + Shadow`) and Background (`Off`,
  `Translucent`, `Solid`). The synthesized ASS header consumes the selected style, and the
  upstream subtitle-style preview page is present and wired to the fork preferences.
- **Subtitle position** keeps the fork's `Auto` rung and lowered Low/Middle/High presets
  (15 / 135 / 255 px), including the letterbox-aware Auto lift through the HUD band, ASS
  alignment, player overlay, and style preview.
- **Watch Party** is restored and adapted to Nuvio content: OWP protocol plus fork adapter,
  room/join screens, Account menu row, Settings routing, player overlay room panel, room prompts,
  and transport/seek/speed routing through the active room. The Nuvio media resolver maps OWP
  descriptors onto the shim catalogue rows and streams.
- **Subtitle assets** (`pkg/subfont-arimo-bold.ttf`, CA bundle, subtitle background scene images)
  are shipped in the fork package.

## Conflicts and regressions resolved

- Restored fork auth/data behavior and merge test fixtures; dropped unwired upstream feature
  files left by the merge.
- Updated preference census tests for the added subtitle style rows:
  per-profile fallbacks `24 → 27`, descriptors `38 → 41`, with garbage fixtures for
  `subtitle_font`, `subtitle_edge`, `subtitle_background`.
- Updated Settings Audio & Subtitles picker tests for the three new picker kinds.
- Updated the More menu placement expectations after adding the Watch Party row.
- Restored the Arimo font and TLS CA bundle after the full suite exposed missing assets.
- Allowed public Watch Party relays in debug builds after the notice is accepted; the TV logs
  showed relay attempts while the debug build refused them locally. Updated the relay test.
- Fixed hostsim dead-code warnings in `watch_party`.
- Added Font/Edge/Background rows to the player Subtitles → Style page and routed their picks
  through `route::select_subtitle_*`; the Style page height pin moved from 262 to 442.

## Non-commentable fork edits

- `tests/fixtures/replay/ALPHABET.json`: Watch Party accessibility namespaces added.
- `.claude/hooks/outbound-guard.py`: fork guard fingerprint restored.
- `rust-modules/Cargo.lock` and any generated proofs were left to their merged values; no new
  dependency was added by the fork wiring.

## Cherry-picked upstream commits (post-merge)

| upstream | local | subject | note |
|---|---|---|---|
| `282babf9a` | `this commit` | Home: the banner's Play and Info work after its shelf pages on (#1857) | clean 3-way apply; one hunk auto-merged into `app/content.rs` over the fork's surrounding content |
| `a112e3d60` | `this commit` | Focus: a remembered card whose key changed still takes the focus back (#1852) | clean 3-way apply over the fork's screen and focus content |
| `b4c13d892` | `this commit` | Card pages: step a held direction on the frame's clock, at an even pace (#1858) | modify/delete conflict on `app/lifecycle_rig_support.rs` (the fork removed that rig file); kept it deleted. All other files auto-merged |
| `979b12473` | `this commit` | ASS subtitles: an event of zero length is not shown (#1838) | clean 3-way apply, no conflicts |
| `2ccce4b1c` | `this commit` | Match a forced external text subtitle in Forced only (#1853) | conflicts in `route/{decision,decision_memory,plan,decision_track_memory_tests}.rs` and locales; kept fork's `sub_choice_standing`, combined it with upstream's Forced-only/source-ready logic, kept fork's relocated locale keys and applied the upstream copy text there, and kept the fork's `sub_choice` test field. Includes `sidecar::restore_stream` from `484835ac4` (see next row) |
| `484835ac4` | `this commit` | Tizen: carry external text sidecars and remote Auto on URI-only (#1824) | partial pick (dependency of #1853): took only the shared `player::sidecar::restore_stream` helper and its unit test; Tizen-specific changes not taken |
| `96439c4cf` | `this commit` | Deps: bump rust-toolchain and notices in /rust-modules (#1861) | conflicts in `THIRD-PARTY-NOTICES.md` (kept fork-only entries, took upstream libc/rustc rows), `base/src/task.rs` (kept fork's `spawn_off_frame_plan` beside upstream's `spawn_off_frame_sized`), and `route/decision.rs` (used upstream's sized resolve worker); the pinned toolchain was installed locally |

## Known gate state

Owner-approved: fix the account/profile audit findings (a stale-roster TV-PIN bypass, seated
profile deletion, slot-keyed local rows surviving deletion, an immortal forgot-PIN arm, a
snapshot-refresh lost wakeup, silent Settings write failures, a custom avatar URL that could
never be replaced by a catalog choice, and app sign-out never reaching the shim) and the
Settings > Profiles / Who's watching UI quality findings, as one separate commit. Fork-only:
the shim routes and account rules (`pmsshim/src/shim_account.rs`, `shim_pms.rs`, `shim_profiles.rs`,
`shim_store.rs`), the profile snapshot and write-outcome machinery
(`plex/src/plex/nuvio_profiles.rs`, including `tv_pin_allows`), the Settings page and the new
avatar picker page (`screens/src/settings_nuvio_profiles.rs`), the catalog strings
(`nuvio-locales/brand.json`) and the replay alphabet (`tests/fixtures/replay/ALPHABET.json`).
Upstream-owned edits, each carrying a `Fork Nuvio:` why-comment beside the edit:
`session/src/auth.rs` (the redb TV-PIN verifier OR-ed into `resumable`,
`may_reuse_seated_profile`, the unprotected-record writer and `offline_activation`),
`session/src/auth/owner/attempt.rs` (the dead-end BACK resume), `session/Cargo.toml`
(test-only dev-dependency on the store crate for the regression tests), `screens/src/profiles.rs`
(the pad decision, the lock badge, the marquee name and the measure-derived title),
`screens/src/family.rs` + `screens/src/settings.rs` + `screens/src/registry.rs` (the
`NuvioAvatarPicker` page variant, mount, heartbeat word and a11y census), and
`src/app/adapters/session.rs` (the erase worker signs the shim out once the upstream clear is
durable), `plex/src/plex/account.rs` (the profile-switch PIN is sent to the shim base as well as
to plex.tv — omitting it made every TV-locked slot reject its correct PIN), and `tests/run.py`
(the dev-route harness cases skip, rather than fail and retry,
when the local config's `PMS_HOST` is a hostname this host cannot pin by origin). On the next
merge, re-check that upstream's roster-cache predicates still consult the
verifier: the whole point of the fix is that two sources of truth must never again be read
one-at-a-time.

Gate results for this slice, on the tree that lands (targeted reruns of each failing gate, not
one end-to-end `make check` — three full runs were spent reaching this point, and the branch
results below are theirs): the full cargo branch **ok** (every workspace crate's unit suite,
including the new stale-roster regression test and the `NuvioAvatarPicker` a11y conformance);
`check-deps` all gates green; `check-module-layers`, `check-placeholders`,
`check-machine-shape`, `test_transition_arguments`, `test_check_machine_shape`,
`test_readonly_dependencies` and `test_readonly_generated` each green after the fixes they
forced (a dev-dependency across a layer boundary, a pure-projection impurity, an unaccounted
loading reference); `make check-nodef` clean. The one red test in the last full run,
`QuietTv.test_the_cli_exposes_panel_with_off_as_default`, is an artifact of editing
`tests/run.py` while that run's harness branch was executing (`inspect.getsource` slices by
stale line numbers); it passes standalone on the final tree, as does a direct probe of the new
skip channel (hostname config skips, dotted-quad config resolves). The dev-route harness scenes
that log `[FAIL] PMS_HOST ... canonical dotted quad` on this host are the same hostname config:
they now skip by design instead of failing and retrying. The ARM cross-build (`make`) links
clean on the same tree. `check-python-rest` then passed in full on this tree; the harness
branch was re-proven by its resolver-covering classes (`MockRouteSideReader`, the
`UriProductRunner` and `UriModeGrading` resolver tests, `QuietTv`) after the absent-define fix
above, rather than by re-running all 760 harness tests — the only branch not re-run wholesale,
and every class that touches the changed resolvers is green.

## Post-merge fork work: hero-first poster scheduling (cold detail art latency)

Owner-directed experiment: on a cold movie/show detail open the page paints at once but
backdrop, clearLogo, cast, trailer thumbnail and episode art pop in over seconds. Three
bounds in `rust-modules/src/app/adapters/poster.rs` (upstream-owned; every edit carries a
`Fork Nuvio:` why-comment) made the hero wait behind ordinary demand:

- The flat worker count becomes `worker_count(cores, mem)`: cores plus two, floored at
  four, capped at twelve, and capped at four under 1 GiB (this TV: four cores, ~1.2 GiB
  → six, the owner's call after measuring eight; a two-core set gets four). The recorded measurement (20 identities, 450–600 ms each,
  mostly the shim's upstream fetch) says the wait is socket reads, not decode CPU, and
  workers park on those reads; the pool also caps concurrent shim `/photo` upstream
  fetches. Workers stay niced below the frame thread and the main-thread upload budget
  (`ui/src/frame/budget.rs`) is untouched — that budget, not the worker count, is what
  admits frame-hitching GPU work.
- A `hero` tag on `Pslot`, stamped by `lookup_art` from the requesting site's verdict:
  `hero_request(path, w)` at the `tex::Source` probe/warm sites (a full-screen box
  `w >= 1280`, which also catches absolute-CDN backdrops, or a whole `art`/`clearLogo`
  path segment) and `true` outright at the logo twins. `next_wanted` ranks drawn hero >
  drawn ordinary > warming hero > warming ordinary, keeping the existing
  newest-frame/LRU order inside each tier.
- `DECODE_BACKLOG_MAX` 8 MiB → 24 MiB: 8 MiB was one 1920×1080 RGBA decode, so one hero
  backdrop landing paused every worker's next claim until its solo upload drained.
  `PREFETCH_OUTSTANDING_MAX` 1 → 4, so speculation uses the larger pool without ever
  outranking visible demand.

`docs/image-cache.md`'s worker/backlog/slot numbers updated to match (recorded here;
Markdown prose carries no inline marker). Host evidence: new tests
`hero_art_is_claimed_before_ordinary_drawn_demand`,
`hero_requests_name_backdrops_and_logos_only`,
`a_hero_probe_stamps_its_slot_and_an_ordinary_one_does_not` and
`worker_count_scales_with_the_set_over_the_measured_floor`,
the prefetch-bound and backlog tests re-based on the new constants; full app-crate suite
1668 passed; `make check-nodef`, `check-list-caps.py` and `check-module-layers.py` green.
Device fps/art-latency verification is the owner's TV test of the deployed build — no
device claim is made from host evidence.

## Post-merge fork work: remove the 1 MiB prebuffer gate

Owner-directed, from the stable device log: on a 4 MiB-piece torrent the
`resolve_open` prebuffer wait never reached 1 MiB (contiguous verified bytes
cannot advance until the whole piece lands), so every cold resolve burned the
full 10 s cap (`prebuffer cap after 10016ms, only 0KiB`) before serving the URL
and the probe/player then waited on the same piece. Fork-only
`stremio/src/torrentengine.rs` now opens the prebuffer session and returns the
loopback URL as soon as metadata is in; the probe-cache `skip_prebuffer` hint
and its plumbing in fork-only `pmsshim/src/shim_pms.rs` are removed. The gate
helpers (`PREBUFFER_BYTES`, `PREBUFFER_MAX_WAIT`, `wait_for_prebuffer`,
`prebuffer_met`, `PrebufferOutcome`) and their tests are deleted.
`ci/list-caps.ini` updated the `[stremio/src/torrentengine.rs::resolve_open]`
classification to drop the removed wait constant and keep the log-hash reason
(upstream-owned; recorded here per the caps rule). `docs/nuvio/{TORRENT-ENGINE,HANDOFF,PLAYBACK}.md` updated to match.
Host evidence: plx_stremio and plx_pmsshim tests plus `make check-nodef`.

## Post-merge fork work: restore the one-gate startup chain (1 MiB prebuffer) (superseded)

The `924ff0274` contract — click a torrent, the engine buffers 1 MiB, the
URL is served — had a bypass in practice (dev-set stable log, 2026-12-11:
`prebuffer skipped (same torrent)` on every restored resume). Fork-owned
`stremio/src/torrentengine.rs` now buffers on every resolve except a
same-hash retry (the probe-cache hint and the restored flag no longer
skip; the 10 s advisory cap is unchanged), and the Dec 15 seedpipe
prebuffer gate polls the session's own `prebuffer_status` until the
1 MiB is contiguous-ready before the URL is served. That prebuffer gate
is the only startup buffering the fork now owns: the second half of this
entry — the 3 s `PrimeProfile::Initial` gate this tree restored on
`feed_pump.rs` — was removed on the owner's direction, so a fresh
progressive load again issues Play at `loadCompleted` exactly as upstream
does and the player's startup prime is upstream's 700/300 ms accepted
depth. `docs/nuvio/TORRENT-ENGINE.md`'s
restored-skip sentence updated to match. Host evidence: plx_play_feed,
plx_stremio, plx_pmsshim and plx_media suites green; device verification
is the owner's TV test of the deployed build.

## Post-merge fork work: the startup gate and the stall-hold time release are removed

Owner-directed, to shrink the upstream merge surface: the old fork's
four-profile startup prime and the three-second progressive stall-hold
release are gone from this tree, and the player, the feed and the route
now take upstream's decisions.

Deleted (all fork-only, so no marker and no upstream conflict):
`play-feed/src/prime_profile.rs` (the policy table and rate sampler),
`playback-contract/src/prime_plan.rs` (the route facts it read), and
`play-feed/src/hold_resume.rs` (the time certificate on a progressive
hold). Upstream surfaces returned to upstream's text:
`play-feed/src/native_executor.rs` (`try_prime`'s gate term and the
Preview arm of `decoder_ready`, the rate sampler, `restart_seek_prime` at
a landing, `prepare_native_open`'s `prime_plan` parameter,
`ProgressiveRelease::Time`, and the `primed:` line's `rate=`/`profile=`
fields), `play-feed/src/feed_pump.rs` (`tick_load`'s `|| Initial` term,
so a fresh progressive load is immediate again), `play-feed/src/feed_state.rs`
(the four Engine fields and `restart_seek_prime`),
`playback-contract/src/feed.rs` (`OpenRequest.prime_plan` replaced by the
`preview` fact the trailer teardown needs), and
`media/src/player/route_start.rs` (the `PrimePlan` construction).
`ci/list-caps.ini` lost the three `prime_profile.rs` classifications with
their constants (upstream-owned; recorded here per the caps rule).

What that costs, stated plainly: a link slower than the file now holds
the progressive stall once, until a queue reaches its byte cap or the
stream ends, instead of releasing on three seconds of playable reserve.
On the fork's torrent sources that is a longer spinner on a slow swarm
than this tree shipped before. The `resolve_open` 1 MiB prebuffer wait was
later removed too (see the section above), leaving the streaming reads and
the player's own prime as the startup path.

Device verification is the owner's TV test of the deployed build.

## Post-merge fork work: dwell touch-probe (one network probe)

A detail read (never a listing read, never a play read) of a resumable torrent
whose decision verdict is already cached now touch-probes in the background
(`touch_remembered_torrent` in fork-only `pmsshim/src/shim_pms.rs`, beside the
warm, plus `ProbeCache::touch_for` in fork-only `pmsshim/src/shim_probe.rs`):
under a 20 s probe deadline it re-reads the container through the engine
loopback so the moov tail and head analyze window are resident in the engine
window before Play, and the player's own demux probe at click time reads local
bytes instead of waiting on swarm delivery. The upstream demuxer still probes
every play — only the byte source changes. Bounded: inflight-claimed per
content key, and the resolve itself is guarded (`sbengine::resolve_stream_guarded`
in fork-only `stremio/src/sbengine.rs`): if another torrent — or another file
of the same torrent — became active during the touch's metadata wait, the
resolve aborts at the `ACTIVE` lock without removing it, so a player switch
always wins; repeats are suppressed for 300 s only while its own stream stays
active (an engine stop clears the window and the next read re-touches, as does
a failed touch on its next read); a failed or aborted touch never replaces the
cached verdict. No upstream-owned source file is touched;
the one non-commentable edit is a classification section for the new bounds
in upstream-owned `ci/list-caps.ini`
(`[pmsshim/src/shim_pms.rs::touch_remembered_torrent]`, class `work`),
recorded here. The same amend re-keys two pre-existing sections of that file
to the renamed enclosing symbols (`resolve_with_sbengine` →
`resolve_with_sbengine_inner`, `remember` → `remember_inner`; reasons
unchanged — the 12-hex log truncations now live in the `_inner` bodies).
Host evidence: plx_pmsshim suite green including the
touch re-probe/claim pins and the guarded-remember pins in `plx_stremio`.
Device verification: the owner TV-tested the deployed pre-amend build
(working, faster; stable log shows `ff: open` at 8–31 ms with touch
window-warmed lines and no crashes); the guarded-resolve amend hardens the
click-during-resolve window that build's log never exercised, and the amended
build's re-verification is the owner's next TV test.

## Meta/enrichment caches: read-through retention, RAM caps raised to 1500

`MetaCache`/`EnrichCache` in fork-only `pmsshim/src/shim_store.rs` no longer
delete durable rows at the in-memory cap: boot loads only the newest rows
into RAM (400→1500 metas, 800→1500 enrichments, owner-directed), `get()`
reads a memory miss through from redb and republishes it, and the store's
50 MiB budget is now the disk retention policy for both tables.
`retain_providers` also scans durable-only rows so a removed addon's metas
cannot read back through; a generation counter bumped by purges stops an
in-flight `get()` snapshot from republishing a purged row, and expired or
undecodable durable rows are deleted only when the stored bytes still match
the ones read. Series episode lists revalidate in the background on every
series open (cached row paints immediately; a landed refresh bumps a
dedicated generation the app polls to re-read an open detail page in place);
the app-side wiring rides the existing account-generation poll shape in
upstream-owned `src/app/run.rs` (Fork Nuvio-marked at the due decision and
loop branch), `src/app/mod.rs` (`meta_gen_seen` field) and `src/app/boot.rs`
(baseline + init), with the accessor in fork-only `src/app/nuvio.rs`. The
non-commentable edit is in upstream-owned
`ci/list-caps.ini`: the `[pmsshim/src/shim_store.rs::META_ROWS]` and
`[pmsshim/src/shim_store.rs::ENRICH_ROWS]` reasons (class `work`, keys
unchanged) now say eviction costs a redb read plus parse, not a refetch.
No commit hash here by design — this entry describes the current tree; the
exact commit is recoverable from `git log`.

## Post-merge fork work: a stop retires the presented-frame facts (the blank resolve)

Owner-reported on the stable install: every feature play or resume showed a
blank panel for the resolve's whole duration, then "Buffering…", then
playback — where a trailer preview still showed "Preparing… → Buffering…".
Cause, from the stable log and the code: the HUD's busy divide
(`src/app/player_presentation.rs`) reads `reported_frame` from the session's
`AttemptView`, which is reset only by `begin_attempt_view` at the next
*physical* start. A logical stop deliberately leaves the last attempt's
evidence standing for the next report tick, so a feature play started right
after a presented frame (the detail page's trailer preview, a previous
movie) found `reported_frame = Some(true)` throughout its resolve and drew
the bare transport spinner instead of the "Preparing…" read-out. A trailer
starting from a clean view was unaffected, which is why it looked normal.

The edit is in upstream-owned `media/src/player/route_start.rs`, Fork
Nuvio-marked at both sites: `mark_attempt_stopped` (engine-less stop) now
clears `reported_frame`/`seen_frame` beside `started`/`ended`, and the live
teardown's terminal facts clear them on a real stop only (`!for_reload` — a
seek's reload keeps its frame facts, so the seek HUD keeps the transport
spinner over the frozen playhead). Report evidence (position, duration,
failure) is retained at both sites; suspend rides the reload arm and is
unchanged. Two pins: `logical_stop_retains_failure_evidence_until_next_attempt`
extended in the same file (engine-less path; presented-frame facts ingested
before the stop must read `None` after it, position retained — red before
the fix), and `a_live_stop_retires_frame_facts_but_a_suspend_keeps_them` in
`media/src/player/pump.rs` over the host-sink rig (live path; mutation-checked:
disabling the live clearing turns it red). `plx_media` full suite green and
`make check-nodef` clean on this tree; the caption itself is device-visible
only, so the owner's next play is the visual check.

## Post-merge fork work: play-start torrent sweep; detail pages dial only, never pull

Owner-reported regression on the stable log: resume torrent movie 1 →
playback → leave player → resume movie 2 → in the middle of Preparing
movie 2, movie 1's torrent was still pulling. Cause: the previous torrent's
release lived in `remember` (only the previously ACTIVE hash, only after
the new metadata landed), while detail-read warms and the dwell touch-probe
opened swarms `remember` cannot see. Two fork-only fixes (the touched trees
`stremio/`, `pmsshim/` and the two docs are fork-only; no inline `Fork
Nuvio:` markers apply): a play resolve now sweeps every other tracked open
torrent at its head (`sweep_others`, with `ACTIVE` cleared if it named a
swept torrent, so no cached engine URL outlives its torrent), and the dwell
touch-probe is removed outright — a detail page warms (dials) only, never
pulls, and its leading-stream pre-probe now skips torrent markers too.
Pins: `a_play_resolve_releases_every_other_open_torrent_at_its_head`
(in `stremio`) and `a_detail_read_warms_the_resume_swarm_but_never_pulls`
(in `pmsshim`). The non-commentable edit is in upstream-owned
`ci/list-caps.ini`: `[stremio/src/sbengine.rs::remember_inner]` re-keyed to
`[stremio/src/sbengine.rs::remember]` (same `min(12)` log truncation, now
in `remember`), `[stremio/src/sbengine.rs::sweep_others]` added (the sweep's
per-torrent log truncation), and `[pmsshim/src/shim_pms.rs::touch_remembered_torrent]`
deleted with the touch. No commit hash here by design — this entry describes
the current tree; the exact commit is recoverable from `git log`.

## Gate results on the merged tree

## Gate results on the merged tree

- `make check` on `aef198b7a` — the tree that fixed the plan worker's stack: **156 steps, all ok**
  (911 s cpu, 417 s wall; cargo 599 s, python 418 s, rest 418 s, harness 377 s). The tree that lands
  differs from it only by `bde1fcb51`: a window-title constant, a comment and this document.
- After that commit, the crate that owns the changed title assertion: `plx_platform_webos` 72
  passed, 0 failed. A full `make check` was not re-run for a string constant, a comment and
  Markdown, and that is the limit of this evidence.
- Per-crate suites on the tree named above: app crate hostsim 1982/0, `plx_screens` 2682/0,
  `plx_plex` 942/0, `plx_play_feed` 444/0.
- ARM cross-build `FLAVOR=stable RELEASE=1`: links and deploys; the binary on the television is
  `51325b80c9fc…`, verified byte-identical against the host build, with the shipping feature set
  (`--no-default-features --features play-uri,play-feed`).
- Scene `sc-s15-trailer-dash` on the host: red on the unfixed `dash.rs`
  (`track open failed: Local`), green with the fix.
- `python3 tools/fork-file-owner.py --audit`: no misplaced markers.
- **Not run**: `fw-compat-reviewer` and `doc-claim-auditor` (both required before a PUSH; this
  landing is local), and `make check-nodef` — the ARM release build above compiles the same
  feature set on the real target.

## Still open before this work is called shipped

- **S15 is not run by CI.** `tests/nuvio-fork-scenes.json` is driven by the manual host loop
  (`tools/nuvio-sim-scenes.py --scenes tests/nuvio-fork-scenes.json`), and no workflow runs it, so a
  tightened pin there is a reader's and a maintainer's check, not a merge gate. The trailer
  regression this merge shipped would still have passed `make check`.
- **The `RELEASE` feature set is only exercised by an ARM release build and a device run.** Both
  regressions this merge shipped were invisible to the host gates for that reason: `make check`
  builds the test profile with `devtriggers` (so the credential scoping kept its loopback
  allowance) and no workflow runs the fork scenes at all.
- **Frame rate and the video plane were not measured.** Trailer playback and direct-play playback
  were verified on the television from this tree, but a host or `route=player` log is not a
  smoothness result; use `ARM_PROFILE=release` and the owner-run `nuvio-tv-loop` for any frame-rate
  claim.
- **No PR was opened**, so no `make build-bench` before/after table exists for the `Makefile`,
  `Cargo.toml`, lockfile and workflow changes this merge carries. One is required if this lands as
  a PR rather than the product branch's own squash.

## Post-merge fork work: Audio Conversion setting and the AC-3 encode lane

Settings > Playback gains **Audio Conversion** (PCM Stereo | AC-3 5.1), directly below Dolby
Vision, and with AC-3 5.1 picked a surround DTS/TrueHD/Opus track at 48 kHz that the app would
decode anyway is encoded to AC-3 5.1 on the TV instead of downmixed to stereo PCM (the fork's
substitute for upstream Auto's server conversion; the shim has no transcoder). The shim's
initial pick also prefers a native track over an app-converted default. Upstream-owned files
edited, each beside a `Fork Nuvio:` marker (the behaviour must be re-applied here on merge):

- `rust-modules/plex/src/plex/session/playback_options.rs` — the `AudioConversion` type.
- `rust-modules/plex/src/plex/session/prefs.rs` — `Preferences::audio_conversion` field, its
  soft-parse, the `AudioConversionPref` row and its descriptor.
- `rust-modules/plex/src/plex/session/prefs/profile_prefs.rs` — the per-profile field, row
  registration and `fill_absent` copy.
- `rust-modules/plex/src/plex/session.rs` — re-exports of the type and marker.
- `rust-modules/media/src/route/prefs.rs` — packed/live cell, `LiveRow`, `Choice` variant,
  getters.
- `rust-modules/media/src/route/plan.rs` — `ResolveEnv::audio_conversion` snapshot and the
  `Plan` carry (five literal sites).
- `rust-modules/media/src/route/decision.rs` — `PlaybackSession::audio_conversion` snapshot
  (+ `RetryContext` carry, `publication()` copy, IDLE), `stream_ac3_encode` gate,
  `stream_pcm` suppression, `audio_decoded_in_app` exclusion, and the new gate test.
- `rust-modules/media/src/player/feed_open.rs` — the capture rewrites the Load codec to `ac3`
  and sets the open's `ac3_encode` on the lane.
- `rust-modules/playback-contract/src/feed.rs` — `OpenStream::ac3_encode`.
- `rust-modules/play-feed/src/open.rs` — `PhysicalOpen::ac3_encode` carry.
- `rust-modules/play-feed/src/native_executor.rs` — `set_ac3_encode` beside `set_pcm_out`
  (never at a playback speed).
- `rust-modules/play-feed/src/ff.rs` — the demuxer's `AC3_ENCODE` gate (app-decode filter,
  native-DTS exclusion, `open_ac3` open, encoder flush at EOF, no PCM batcher/reframe).
- `rust-modules/play-feed/src/ff_pcm.rs` — `PcmDecoder::open_ac3`, `Ac3Enc` (parameters-seeded
  encoder context, 1536-sample accumulator, remap coefficients), layout mapping + tests.
- `rust-modules/play-feed/src/lib.rs` — `set_ac3_encode` export.
- `rust-modules/media-codecs/src/ffi.rs` — `OFF_ACODEC_*` context offsets (proven below).
- `rust-modules/screens/src/preferences.rs` — the picker row below Dolby Vision (stable key
  22, a11y id, options/readout/save arms); `preferences/picker.rs` (local-save arm);
  `family.rs` (`PickerKind::AudioConversion` + parent).
- `rust-modules/src/app/preferences.rs` — the `Choice::AudioConversion` write-door arm.
- `ci/build-ffmpeg.sh` — `--enable-encoder=ac3` for every build (the native encoder, inside
  the existing LGPL libavcodec; the dev-only `mpeg1video` gate is unchanged).
- `ci/ffabi-assert.c` — `OFF_ACODEC_*` asserts on both pointer widths.
- `ci/list-caps.ini` — two `format` classifications for the new encode lane's cap-shaped sites
  (`ac3_channel_names` truncate, `send_block` slice); the file's own header is the record.

Non-commentable edits recorded here instead: `nuvio-locales/brand.json` gains four `add` keys
(`settings.playback.audio_conversion[.copy|.pcm_stereo|.ac3_surround]`, all fourteen languages,
English except the title's es/be/ru/pl) for the row above. Test-file census updates ride along
in the same files (`prefs_tests`, `profile_prefs_tests`, `preferences_tests`,
`decision_resolve_route_tests`, `decision_version_tests`, `ff_pcm_decode_tests`,
`pmsshim/src/shim_pms.rs` fixtures), each beside its edit.

Offsets were proven, not assumed: an offsetof probe compiled against the vendored headers for
host 64-bit and for ARM32 (NDK cross gcc, read back from the object), then the `ffabi-assert.c`
table above compiled clean at both widths (host cc against `vendor/ffmpeg-prefix-host`, cross
cc against the cache ARM build tree — the vendor ARM prefix is a trimmed staging with no
`avformat.h`). The encoder steps (parameters seeding, time_base/sample_fmt/sample_rate/bit_rate/
layout pokes, frame_size 1536 gate, initial_padding 256, packet pts = frame pts − padding) were
exercised against the rebuilt bundled host libraries by a C harness using the same numeric
offsets; the Rust roundtrip test (`a_dts_51_encodes_to_ac3_51_through_the_bundled_encoder`)
runs under `make check-ffmpeg`, whose staging is macOS-only — on this Linux host every
`ff::pcm_decode_tests` case fails identically at the dynlib loader, pre-existing and unrelated.
**Device-tested by the owner 2026-12-12** (debug deploy from this tree, 7500PSC): a TrueHD
track with the pick on took the lane — event log shows `start_bufferfeed: app AC-3 encode on`,
`ff: truehd -> AC-3 encode on`, `ff: ac3 encoder open (delay 256 samples)` — and played
through; the owner reports it works. No AVR format readout or lip-sync measurement was
recorded, and the DTS-HD MA core-shape path (lazy encoder init from the decoded core frame)
has not had a device run. The lane defaults off (PCM Stereo), so no behaviour changes until a
viewer picks AC-3 5.1. Deliberately NOT done: `ui_preferences` in
`src/app/bootstrap.rs` does not capture `audio_conversion` (its 13-field census `SHAPE` would
have to bump and every committed replay recording would refuse; the field serializes absent at
the default, so old recordings still validate). Consequence, accepted for this slice: no
recording/replay can capture `Ac3Surround`, so the lane has no replay coverage until someone
re-records on the simulator with the bumped shape.

## Post-merge fork work: a profile rename/avatar applies without a restart

Settings > Who's watching? writes landed (the account held the new name/avatar, a restart
proved it) but nothing in the running app showed them: the Settings page reloaded its form on
the snapshot tick without presenting a frame, and every other surface reads display identity
from records built at sign-in/switch time — the session's persisted tiles/seated user and the
owner-published profile behind the chip — which no profile save ever refreshed. Three fork
mechanisms now close it, each riding an existing door: the page and avatar picker invalidate
on a landed generation (the root page's landing rule); the profiles snapshot refresh mirrors
its rows into the persisted session records through the queued session update (display fields
only — identity, tokens and the owner-set lock flag are untouched, and an empty fetch syncs
nothing); the chip and the account menu header overlay the seated slot's snapshot row for
display, since the owner-published profile only the session owner may republish. Upstream-owned
files edited, each beside a `Fork Nuvio:` marker (re-apply on merge):

- `rust-modules/src/app/chrome.rs` — `ChromeSnapshot::profiles_generation` watch beside
  `session_watch`; in `refresh_with_profile`'s profile branch the seated slot's snapshot
  name/thumb overlay (identity/credentials stay the published record's).
- `rust-modules/screens/src/account_menu.rs` — the same name overlay in `AccountMenuScreen::build`
  (the menu's logical header string, rebuilt on the visible-session landing the sync raises;
  the drawn head is dropped when it repeats the chip, so the visible surface is the chip).

Fork-only files in the same slice (no marker, no merge surface):
`plex/src/plex/nuvio_profiles.rs` (`profile_for_uuid`, `with_profile_tiles` +
`sync_session_tiles` on the refresh publish, `publish_for_test` seam) and
`screens/src/settings_nuvio_profiles.rs` (the two tick invalidations).

## Post-merge fork work: Share main addons applies (and un-applies) in place

Toggling *Share main addons* on a secondary profile saved account-side but re-resolved
nothing in the running app: the profiles push never reloaded the seated profile, the manual
Sync and boot fingerprint probes reloaded profile 1 (`load_profile(None)` resolves the first
profile) instead of the seated one and re-stamped the fingerprint with the main set, and an
explicit load resolving an empty set installed nothing — so the borrowed set and its
catalogues stayed live after turning share off, until a restart plus a fresh pick
re-resolved the profile. Now the save route, after the push lands, checks the seated
resolution off the request path against the fingerprint the last install remembered and
reloads the seated profile when it moved (renames/avatars fingerprint identically and
reload nothing; the check must not run inline — sequential backend reads held the 200 past
the app's transfer cutoff and a landed save reported as failed); the boot probe and Sync
reload the seated profile through `Account::reload_seated_profile`; and an explicit load
installs even an empty resolved set (the implicit first load keeps the boot set standing,
as before). The profile-load worker's seat (`seat_loaded_prefs`) takes the locks in the
prefs save's order — write lock first, then library held across the seat's
recheck/publish/persist, both dropped before the manifest fetch — where the old order
(library held into the write lock, write lock held across the fetch) deadlocked
same-profile reloads against prefs saves; the host test
`a_profile_seat_and_a_prefs_save_cannot_deadlock_on_lock_order` was observed hanging on the
extracted old order (RED) and pins the fix. The fingerprint stamp lands only after the sink
reports its durable persist succeeded, so a failed file write cannot bless a borrowed
durable set past the next boot probe. All fork-only files, no upstream surface:
`pmsshim/src/shim_account.rs` (`reload_seated_profile`, the `explicit` install rule,
`seat_loaded_prefs`), `pmsshim/src/shim_pms.rs` (`resolution_moved` + the route's async
stored-fingerprint check), `src/app/nuvio.rs` and `src/app/nuvio_addons.rs` (the two
probe/sync callers).

## Post-merge fork work: fast torrent resume (restored gate skip, resume seek floors)

A torrent resume took 5-10 s to first picture on the dev set despite a cached probe and a
restored swarm: the resolve prebuffer gate waited on head-of-file downloads a resume never
plays, and the Resume prime profile demanded 3 s accepted before Play. Both are the old
fork's settings, restored: a restored swarm skips the prebuffer gate entirely
(`stremio/src/sbengine.rs`, `resolve_open`), and a cold resume primes at the seek floors
(700/300 ms accepted, no rate proof — `play-feed/src/prime_profile.rs`, `Resume` policy).
The two Rust files are fork-only (no `Fork Nuvio:` markers — they never meet upstream). The one
upstream-owned, non-commentable surface is `ci/list-caps.ini`: the `RESUME_PRIME_BUDGET_MS`
classification section is removed with the constant (recorded here per the caps rule; the
`SEEK_PRIME_BUDGET_MS` section stays). The resolve log now names the skip reason
(`skipped (restored swarm)` vs `skipped (same torrent)`), since the shared wording previously
misdiagnosed restored resumes. Documented in `TORRENT-ENGINE.md` §5 and `PLAYBACK.md`
(Startup prime).

## Local integration of the webOS test branch

The test build combines the Nuvio tree through the visitor-token refresh with
the source changes available in the 0.3.8 IPK branch. Later IPK-only revisions
provide no corresponding Rust updates. The package uses the debug app identity
with release features so it can be installed alongside the stable app.

The shared track menu owns playback-only offset and subtitle sync actions.
Preplay skips those actions. External audio uses the current DASH reader and
the same guarded codec lookups as the primary input. PCM analysis stays separate
from AC-3 output. The profile catalogue order is applied before the local Home
row limit. The combined rating display remains the source of detail ratings.

The build fingerprint covers all optional Nuvio configuration. The layer and
cap inventories include the source formatter, synchronization bounds and Home
row limit. The brand catalog supplies the additional menu labels.

The debug package check also grades the nightly artwork. Regenerated both
nightly launcher sizes with tools/mkicons.py from pkg/largeIcon.png so their
background agrees with the app descriptor. On the x86_64 build host the GCC
12 cross driver needs -no-pie on the final application link to preserve
the ET_EXEC image base. The bundled torrent engine comes from the verified
v0.1.4 release IPK. This build has no dedicated TMDB key.
The local ARM GCC wrapper selects -mfloat-abi=softfp -mfpu=neon for
src/svg.o and the diagnostic library to match the SDK floating-point policy.

Full `make check` passed on the amended merge tree: all 160 Python check steps, the 761-test
harness (2 skipped), and the cargo unit suites are green. The final tree also carries the
regenerated fork proof certificates in `ci/fork_proofs/` and the restored `public-roots.pem`
packaging entries. The branch has been pushed to GitHub.

## Native webOS 0.4.0

Integrated Rofocale11/nuvio-native through 284ec8dc9d89216169a31ca2784af13c98407f08
(v0.1.8 and v0.1.9 plus follow-ups) on 0cbf2fc8b. Kept Native source selection,
landscape Home and fork workflows. Disabled receiver offer. ALPHABET.json includes
nuvio-sources. Package and Cargo metadata target 0.4.0. The update catalog is
owned by this fork. See [release notes and device checks](0.4.0.md).
