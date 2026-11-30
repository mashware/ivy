---
id: asp_independent-consent-authorities_cvkps7
slug: independent-consent-authorities
name: Codex credential access and official-client launch are separate consent authorities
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
- Feed::show
- AllowanceView::show
content_hashes:
  crates/app/src/usage/oauth/feed.rs: sha256:28c27822a30654c528eb8e7e6aa9bd567bfe87a54a6163d9b57cad45f2775763
  crates/app/src/usage/allowances.rs: sha256:9a66a0f72ed60fe4c129a0350f371d22185b8c5ccb596eff91e3a29941fa5cc1
  crates/app/src/settings/usage.rs: sha256:0422383ddadc8cebe5f896003ad2007718e766b9b8591fd08c2c49905dd630bc
  crates/app/src/usage/consent.rs: sha256:6a086f1991ed575dd453e84be8c600b0301fb5eeff4dbd7513177bbe71657090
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
