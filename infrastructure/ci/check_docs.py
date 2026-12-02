#!/usr/bin/env python3
"""Validate the bilingual documentation tree.

The check is intentionally dependency-free so it runs locally and in CI with
any Python 3.8+ interpreter. It reports:

* relative links and images whose target does not exist;
* relative links and images whose target differs only by letter case from the
  real file (a checkout that works on Windows but breaks on Linux CI);
* ``#fragment`` links whose anchor is missing (explicit ``<a id>`` anchors and
  GitHub heading slugs are both accepted);
* missing or non-reciprocal language switchers on mirrored EN/UA pages;
* English pages whose deliberate anchors are absent from the Ukrainian page;
* mirrored pages that exist in only one language.

Usage:
    python3 infrastructure/ci/check_docs.py
    python3 infrastructure/ci/check_docs.py --root /path/to/checkout

Exit status is 0 when the tree is consistent and 1 when problems are found.
"""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path
from typing import Dict, Iterator, List, Optional, Sequence, Set, Tuple
from urllib.parse import unquote

EN_DIR = "docs/en"
UA_DIR = "docs/ua"
ROOT_PAIRS = (("README.md", "README.ua.md"),)
EXTRA_PAGES = ("docs/README.md",)
SWITCHER_WINDOW = 5
EXTERNAL_PREFIXES = ("http://", "https://", "mailto:", "tel:", "data:", "//")

FENCED_CODE = re.compile(r"(?ms)^(?P<fence>`{3,}|~{3,}).*?^(?P=fence)[ \t]*$")
INLINE_CODE = re.compile(r"`[^`\n]*`")
MARKDOWN_LINK = re.compile(
    r"(?<!!)\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+[\"'][^\"']*[\"'])?\s*\)"
)
MARKDOWN_IMAGE = re.compile(r"!\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+[\"'][^\"']*[\"'])?\s*\)")
HTML_LINK = re.compile(r"<a\b[^>]*\bhref=[\"']([^\"']+)[\"']", re.IGNORECASE)
HTML_IMAGE = re.compile(r"<img\b[^>]*\bsrc=[\"']([^\"']+)[\"']", re.IGNORECASE)
EXPLICIT_ANCHOR = re.compile(r"<a\b[^>]*\b(?:id|name)=[\"']([^\"']+)[\"']", re.IGNORECASE)
HEADING = re.compile(r"^(#{1,6})[ \t]+(.+?)[ \t]*#*[ \t]*$", re.MULTILINE)

Problem = str


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def strip_code(text: str) -> str:
    """Remove fenced and inline code so examples are not validated as links."""
    text = FENCED_CODE.sub("", text)
    return INLINE_CODE.sub("", text)


def github_slug(heading: str) -> str:
    """Approximate the anchor GitHub generates for a Markdown heading."""
    text = heading.strip().lower()
    text = re.sub(r"<[^>]+>", "", text)
    text = re.sub(r"[^\w\s-]", "", text, flags=re.UNICODE)
    return re.sub(r"\s+", "-", text)


def line_number(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def links_in(text: str) -> Iterator[Tuple[int, str]]:
    clean = strip_code(text)
    for pattern in (MARKDOWN_LINK, HTML_LINK):
        for match in pattern.finditer(clean):
            yield match.start(), match.group(1)


def images_in(text: str) -> Iterator[Tuple[int, str]]:
    clean = strip_code(text)
    for pattern in (MARKDOWN_IMAGE, HTML_IMAGE):
        for match in pattern.finditer(clean):
            yield match.start(), match.group(1)


def explicit_anchors(path: Path) -> Set[str]:
    return set(EXPLICIT_ANCHOR.findall(read_text(path)))


def anchors(path: Path) -> Set[str]:
    text = read_text(path)
    found = set(EXPLICIT_ANCHOR.findall(text))
    for _, heading in HEADING.findall(strip_code(text)):
        found.add(github_slug(heading))
    return found


def is_external(target: str) -> bool:
    lowered = target.lower()
    return lowered.startswith(EXTERNAL_PREFIXES)


def split_target(raw: str) -> Tuple[str, str]:
    target, _, fragment = raw.partition("#")
    target = unquote(target.partition("?")[0])
    return target, unquote(fragment)


def display(page: Path, root: Path) -> str:
    try:
        return str(page.relative_to(root))
    except ValueError:
        return str(page)


def mirrored_pages(root: Path) -> List[Tuple[Path, Path]]:
    """Return (english, ukrainian) page pairs, including the root READMEs."""
    pairs: List[Tuple[Path, Path]] = []
    english_root = root / EN_DIR
    ukrainian_root = root / UA_DIR
    if english_root.is_dir():
        for page in sorted(english_root.rglob("*.md")):
            pairs.append((page, ukrainian_root / page.relative_to(english_root)))
    if ukrainian_root.is_dir():
        known = {ukrainian for _, ukrainian in pairs}
        for page in sorted(ukrainian_root.rglob("*.md")):
            if page not in known:
                pairs.append((english_root / page.relative_to(ukrainian_root), page))
    for english_name, ukrainian_name in ROOT_PAIRS:
        english = root / english_name
        ukrainian = root / ukrainian_name
        if english.exists() or ukrainian.exists():
            pairs.append((english, ukrainian))
    return pairs


LISTING_CACHE: Dict[Path, Optional[Set[str]]] = {}


def directory_entries(directory: Path) -> Optional[Set[str]]:
    """Return the exact entry names of a directory, or None if unreadable."""
    if directory not in LISTING_CACHE:
        try:
            LISTING_CACHE[directory] = set(os.listdir(directory))
        except OSError:
            LISTING_CACHE[directory] = None
    return LISTING_CACHE[directory]


def resolve(page: Path, raw: str) -> Path:
    """Normalize a link target without consulting the filesystem.

    ``Path.resolve`` is deliberately not used: on Windows it rewrites every
    component to its on-disk case, which would hide links that only work on a
    case-insensitive filesystem and break on Linux (where CI runs).
    """
    target, _ = split_target(raw)
    if not target:
        return page
    return Path(os.path.normpath(page.parent / target))


def exists_exact(path: Path, root: Path) -> bool:
    """Check existence while requiring the exact case of every component."""
    try:
        parts = path.relative_to(root).parts
    except ValueError:
        return path.exists()
    current = root
    for part in parts:
        entries = directory_entries(current)
        if entries is None or part not in entries:
            return False
        current = current / part
    return True


def missing_target_kind(destination: Path, root: Path, noun: str = "link") -> Optional[str]:
    """Explain why a target is unusable, or return None when it is fine."""
    if exists_exact(destination, root):
        return None
    if destination.exists():
        return f"{noun} target has the wrong letter case"
    return f"broken {noun} target"


def check_links(root: Path, page: Path) -> List[Problem]:
    problems: List[Problem] = []
    text = read_text(page)
    relative = display(page, root)
    for offset, raw in links_in(text):
        if is_external(raw):
            continue
        destination = resolve(page, raw)
        location = f"{relative}:{line_number(text, offset)}"
        problem = missing_target_kind(destination, root)
        if problem:
            problems.append(f"{location}: {problem}: {raw}")
            continue
        _, fragment = split_target(raw)
        if fragment and destination.is_file():
            if fragment not in anchors(destination):
                problems.append(
                    f"{location}: missing anchor #{fragment} in {display(destination, root)}"
                )
    for offset, raw in images_in(text):
        if is_external(raw):
            continue
        destination = resolve(page, raw)
        location = f"{relative}:{line_number(text, offset)}"
        problem = missing_target_kind(destination, root, noun="image")
        if problem:
            problems.append(f"{location}: {problem}: {raw}")
    return problems


def switcher_targets(page: Path) -> Set[Path]:
    text = read_text(page)
    head = "\n".join(text.splitlines()[:SWITCHER_WINDOW])
    targets: Set[Path] = set()
    for _, raw in links_in(head):
        if is_external(raw):
            continue
        targets.add(resolve(page, raw))
    return targets


def check_pair(root: Path, english: Path, ukrainian: Path) -> List[Problem]:
    problems: List[Problem] = []
    english_name = display(english, root)
    ukrainian_name = display(ukrainian, root)
    if not english.exists():
        problems.append(f"{ukrainian_name}: missing English counterpart {english_name}")
        return problems
    if not ukrainian.exists():
        problems.append(f"{english_name}: missing Ukrainian counterpart {ukrainian_name}")
        return problems

    english_targets = {path.resolve() for path in switcher_targets(english)}
    ukrainian_targets = {path.resolve() for path in switcher_targets(ukrainian)}
    if ukrainian.resolve() not in english_targets:
        problems.append(
            f"{english_name}: language switcher does not link to {ukrainian_name}"
        )
    if english.resolve() not in ukrainian_targets:
        problems.append(
            f"{ukrainian_name}: language switcher does not link to {english_name}"
        )

    missing = sorted(explicit_anchors(english) - explicit_anchors(ukrainian))
    if missing:
        problems.append(
            f"{ukrainian_name}: missing anchors used by the English page: "
            + ", ".join(f"#{anchor}" for anchor in missing)
        )
    return problems


def check(root: Path) -> List[Problem]:
    root = root.resolve()
    LISTING_CACHE.clear()
    problems: List[Problem] = []
    pairs = mirrored_pages(root)
    pages: Set[Path] = set()
    for name in EXTRA_PAGES:
        extra = root / name
        if extra.exists():
            pages.add(extra)
    for english, ukrainian in pairs:
        for page in (english, ukrainian):
            if page.exists():
                pages.add(page)
        try:
            problems.extend(check_pair(root, english, ukrainian))
        except UnicodeDecodeError:
            problems.append(f"{display(english, root)}: not valid UTF-8")
    for page in sorted(pages):
        try:
            problems.extend(check_links(root, page))
        except UnicodeDecodeError:
            problems.append(f"{display(page, root)}: not valid UTF-8")
    return problems


def page_count(root: Path) -> int:
    pages = {page for pair in mirrored_pages(root) for page in pair if page.exists()}
    pages.update(root / name for name in EXTRA_PAGES if (root / name).exists())
    return len(pages)


def report(problems: Sequence[Problem], root: Path, stream=sys.stdout) -> None:
    pages = page_count(root)
    if not problems:
        print(f"Documentation check passed for {pages} pages.", file=stream)
        return
    print(f"Documentation check found {len(problems)} problem(s):", file=stream)
    for problem in problems:
        print(f"  - {problem}", file=stream)


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parents[2],
        help="repository root to scan (default: the checkout containing this script)",
    )
    arguments = parser.parse_args(argv)
    root = arguments.root.resolve()
    problems = check(root)
    report(problems, root)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
