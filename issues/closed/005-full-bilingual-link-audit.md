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
- Added `infrastructure/ci/test_check_docs.py` with ten unit tests covering the
  pass case and each failure mode.
- Added the `Docs` workflow (`.github/workflows/docs.yml`), which runs the unit
  tests and the checker for documentation changes and pushes to `main`.
- Documented the local commands in `docs/en/development.md` and
  `docs/ua/development.md`.

## Validation

- `python infrastructure/ci/check_docs.py` passes for 47 pages.
- `python -m unittest discover -s infrastructure/ci -p "test_*.py"` passes:
  10 tests.
- The check found no broken links or anchors in the current tree; Ukrainian
  pages may carry extra anchors, while every English explicit anchor must exist
  on the Ukrainian counterpart.
