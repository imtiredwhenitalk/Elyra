# Full bilingual link and anchor audit

- Status: done
- Labels: documentation, i18n
- Area: `docs/en/**`, `docs/ua/**`, root READMEs

## Problem

The documentation set is bilingual with reciprocal language switchers, but new
pages and future edits can drift: English-compatible anchors must exist on
Ukrainian pages, and every relative link must resolve in both trees.

## Proposed work

- Add a script that walks both documentation trees and validates relative links,
  fragments, and language switchers.
- Run it in CI for documentation changes.
- Report cross-language pages that lack matching anchors.

## Acceptance criteria

- [x] The script fails on broken links, missing switchers, or missing anchors.
- [x] Both languages pass with the current 22-page-per-language set.
- [x] EN/UA docs explain how to run the check locally.

## Fix

- Added `infrastructure/ci/check_docs.py`, a dependency-free Python 3 checker
  for relative links, images, `#fragment` anchors (explicit `<a id>` anchors and
  GitHub heading slugs), reciprocal EN/UA language switchers, mirrored page
  pairs, and explicit anchors that exist only on the English side.
- Link targets are resolved without `Path.resolve()` and compared with exact
  letter case, so a link that only works on a case-insensitive filesystem fails
  the check instead of passing locally and failing on Linux CI.
- Added `infrastructure/ci/test_check_docs.py` with eleven unit tests covering
  the pass case and each failure mode, including wrong letter case.
- Added the `Docs` workflow (`.github/workflows/docs.yml`), which runs the unit
  tests and the checker for documentation changes and pushes to `main`.
- Fixed 14 links that used `architecture.md` where the file is
  `ARCHITECTURE.md` in `docs/en` and `docs/ua` (index, architecture, server,
  development and Tauri command pages), and corrected the same path in `ai.md`.
- Documented the local commands in `docs/en/development.md` and
  `docs/ua/development.md`.

## Validation

- `python infrastructure/ci/check_docs.py` passes for 47 pages.
- `python -m unittest discover -s infrastructure/ci -p "test_*.py"` passes:
  11 tests.
- The check found no broken links or anchors in the current tree; Ukrainian
  pages may carry extra anchors, while every English explicit anchor must exist
  on the Ukrainian counterpart.
- The first CI run of the `Docs` workflow found the 14 letter-case links above;
  after the fix the same check passes both locally and in CI.
