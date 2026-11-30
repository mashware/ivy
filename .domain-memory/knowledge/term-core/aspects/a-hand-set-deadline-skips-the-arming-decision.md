---
id: asp_a-hand-set-deadline-skips-the-arming-decision_48vm42
slug: a-hand-set-deadline-skips-the-arming-decision
name: 'The saving tests expire the deadline by hand, which walks past the arming decision: a rule
  that lives in arming is invisible to them'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-25T11:15:29.643Z'
updated_at: '2026-11-30T10:29:32.204Z'
last_verified: '2026-11-30T10:29:32.204Z'
file_paths:
- crates/app/src/lib.rs
- crates/app/src/session.rs
- crates/app/src/usage/oauth/feed.rs
- crates/app/src/usage/oauth/tests.rs
- crates/app/src/usage.rs
symbols:
- save_due
- check_whether_the_layout_moved
- save_if_due
- Persistence::will_never_write
- physical_reads_follow_completion_and_open_view_boundaries
- visible_consent_controls_are_independent_forget_on_disable_and_restart_off
- measured_frames_do_not_admit_enabled_oauth_workers
content_hashes:
  crates/app/src/lib.rs: sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68
  crates/app/src/session.rs: sha256:834c10e0547ad4c8f00cc3d08cdf4fc08da8cd747e8b84e38c0e675bbccc339a
  crates/app/src/usage/oauth/feed.rs: sha256:28c27822a30654c528eb8e7e6aa9bd567bfe87a54a6163d9b57cad45f2775763
  crates/app/src/usage/oauth/tests.rs: sha256:def9a7d170c4dd7bb231aa3d0b7d56d88ca547d016dcea219abead3208a26d99
  crates/app/src/usage.rs: sha256:0406ac33b0f9d27563515a24991e5060033f045c15a9bc545e22a2078f3a06de
tags:
- tests
- test-disguise
- d30
- d16
feature_id: feat_term-core_nx0g1r
---


## What it does

**The idiom every layout-saving test in `lib.rs` uses to avoid waiting half a second is
`window.persistence.save_due = Some(Instant::now() - SAVE_DELAY)` followed by
`save_if_due()`.** It tests what happens *on expiry* — and by writing the deadline itself
it **skips the decision of whether a deadline should exist at all**, which lives in
`check_whether_the_layout_moved`.

> **So any rule that belongs to arming — «do not arm when X» — passes a test written in
that idiom whether the rule exists or not.** Worse, when the rule is correct the idiom can
make the test fail for the wrong reason: the hand-set deadline forces the attempt the rule
was preventing.

Measured in #185 (September 2026). The first version of the fix gated in `save_now`;
moving that gate to just before the write kept **every** test green while the copy,
comparison and validation it claimed to remove were paid again — the D30 disguise of
asserting a counter instead of the effect. The review moved the gate to arming, and at
that point the attempts tests, still hand-setting the deadline, reported 3 attempts under
a correct fix.

**The shape that binds**: expire only a deadline the change actually armed — `if
window.persistence.save_due.is_some() { window.persistence.save_due = Some(past) }` — and,
where arming must not happen, assert `save_due` is `None` after a change. With that,
removing the arming gate turns both attempts tests red. Any new test about *when* the
layout is saved should start from this shape rather than from the neighbouring tests.

The same disguise applies to worker schedules and consent. Assigning last_finished and
checking due() skips admission and completion stamping; auto-enabling a stub skips the
visible checkbox. Drive an actual blocked worker to completion at a controlled logical
instant and count physical calls at completion+299/+300 and opened+59/+60. A default-off
producer cannot prove measurement suppression: enable it, prove a normal frame starts it,
then prove a measured frame admits none and a later normal frame resumes it. Three #300
tests passed; five compiling mutations disconnecting enable/forgetting, completion
stamping/admission or measurement gating each failed the named runtime assertion, with
exact restoration.

## Where it lives

`crates/app/src/lib.rs` test module: helper `attempts_over_three_changes` (the binding
shape) beside `when_the_deadline_expires_the_layout_ends_up_on_disk`,
`a_write_failure_is_retried_with_the_next_change` and the others that still hand-set it,
which is fine for rules about expiry. The arming decision is
`check_whether_the_layout_moved` in `crates/app/src/session.rs`.

**Since #184 the deadline is a field of `session::Persistence`, not of `Window`** — hence
`window.persistence.save_due` above, and `last_written` beside it. A test that replaces
`window.persistence` therefore also drops any armed deadline and the last write, so it
must swap it before anything moves the layout; every test that does so today swaps it on
the line right after `window_with`.

crates/app/src/usage/oauth/feed.rs
(physical_reads_follow_completion_and_open_view_boundaries);
crates/app/src/usage/oauth/tests.rs
(visible_consent_controls_are_independent_forget_on_disable_and_restart_off,
measured_frames_do_not_admit_enabled_oauth_workers); crates/app/src/usage.rs (begin_pass).
New Linux #300 evidence complements the historical saving tests; their older measurements
are not renewed.
