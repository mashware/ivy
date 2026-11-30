---
id: asp_independent-consent-authorities_cvkps7
slug: independent-consent-authorities
name: >-
  Codex credential access and official-client launch are separate consent
  authorities
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T09:59:32.632Z'
updated_at: '2026-11-30T09:59:32.632Z'
last_verified: '2026-11-30T09:59:32.632Z'
file_paths:
  - crates/app/src/usage/oauth/feed.rs
  - crates/app/src/usage/allowances.rs
  - crates/app/src/settings/usage.rs
  - crates/app/src/usage/consent.rs
symbols:
  - 'Feed::show'
  - 'AllowanceView::show'
content_hashes:
  crates/app/src/usage/allowances.rs: 'sha256:e6e7270e11c2a5be189f2c2b599abb5a1aa5ee1f28e6cdfe0d83d3af9a6912d0'
tags:
  - codex
  - consent
  - permissions
  - settings
feature_id: feat_codex-official-allowances_k0d5m7
---

## What it does

A permission to read Codex sign-in credentials and send them to chatgpt.com does not authorize launching the installed official client; permission to launch that client does not authorize Ivy to read its credential directly. Persisting one boolean that restores both would silently widen an existing authorization. Preserve the exact source the person enabled, with independent default-off saved grants; presentation choices and local-history collection authorize neither source.

Evidence: issue302 inventory found separate source disclosures in Feed::show and AllowanceView::show; the Settings Save/apply/restart witnesses exercise all four source-grant combinations with safe physical-admission fixtures, and native Linux/X11 separately restored each saved grant.

## Where it lives

The existing source disclosures live in crates/app/src/usage/oauth/feed.rs and crates/app/src/usage/allowances.rs. Persistent source choices and their preserving transaction are in settings/usage.rs, settings/editor/view/usage.rs and usage/consent.rs. Product decision D137 records the authorization boundary.
