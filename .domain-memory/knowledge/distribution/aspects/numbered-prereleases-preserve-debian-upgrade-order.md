---
id: asp_numbered-prereleases-preserve-debian-upgrade-order_jhyx8y
slug: numbered-prereleases-preserve-debian-upgrade-order
name: Numbered prereleases preserve Debian and SemVer upgrade ordering
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-09T08:41:44.785Z'
updated_at: '2026-11-30T10:30:04.923Z'
last_verified: '2026-11-30T10:30:04.923Z'
file_paths:
- scripts/release.py
- scripts/package-linux.sh
- scripts/test_release.py
- docs/02-decisions.md
symbols: []
content_hashes:
  scripts/release.py: sha256:d14c55fd8fcc5f712e393bed68d6e33a7439ba41e84d37422ce942cc3df4d549
  scripts/package-linux.sh: sha256:76d181ff392b7571b321f1d5b27adcc30d7d43511b2381b6df87ec1d80396759
  scripts/test_release.py: sha256:af7033cc906d0acd79dbfec43028db999bf6b0d5484d418ed27a0ac1c94a4a34
  docs/02-decisions.md: sha256:420788d30a2c673330e37113abb4e88e955df311ccaa19e1b9ffa12207a1525e
tags:
- distribution
- debian
- semver
- release
feature_id: feat_distribution_kb0x1w
---


## What it does

A plain SemVer hyphen-to-Debian-tilde conversion is restricted to stable MAJOR.MINOR.PATCH and
numbered alpha.N, beta.N, rc.N labels. General prerelease identifiers have different
ordering/equality in dpkg: dpkg sorts ~rc10 greater than ~rc2 although SemVer lexical rc10
precedes rc2, and dpkg equates ~alpha01 with ~alpha1. Accepting arbitrary labels can silently
prevent upgrades or merge release identities. Numeric fields must have no leading zeroes; build
metadata is outside this initial release vocabulary.

## Where it lives

scripts/release.py version()/deb_version(), scripts/package-linux.sh version guard,
scripts/test_release.py actual dpkg ordering and Bash guard tests; docs/02-decisions.md D76.
Direct dpkg --compare-versions reproductions and mutation tests in delivery343 confirmed the
mismatches.
