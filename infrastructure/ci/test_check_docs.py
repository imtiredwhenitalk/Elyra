"""Unit tests for infrastructure/ci/check_docs.py."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

import check_docs


EN_SWITCHER = '> 🌐 **English** · [Українська](../ua/page.md)\n'
UA_SWITCHER = '> 🌐 [English](../en/page.md) · **Українська**\n'
EN_EXTRA_SWITCHER = '> 🌐 **English** · [Українська](../ua/extra.md)\n'
UA_EXTRA_SWITCHER = '> 🌐 [English](../en/extra.md) · **Українська**\n'


class CheckDocsTest(unittest.TestCase):
    def setUp(self) -> None:
        self._temp = tempfile.TemporaryDirectory()
        self.addCleanup(self._temp.cleanup)
        self.root = Path(self._temp.name)
        (self.root / "docs" / "en").mkdir(parents=True)
        (self.root / "docs" / "ua").mkdir(parents=True)

    def write(self, relative: str, text: str) -> Path:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        return path

    def write_pair(self, english_body: str = "", ukrainian_body: str = "") -> None:
        self.write(
            "docs/en/page.md",
            EN_SWITCHER
            + "\n# Page\n\n<a id=\"shared\"></a>\n## Shared\n\n"
            + english_body,
        )
        self.write(
            "docs/ua/page.md",
            UA_SWITCHER
            + "\n# Сторінка\n\n<a id=\"shared\"></a>\n## Спільне\n\n"
            + ukrainian_body,
        )

    def write_root_readmes(self) -> None:
        self.write("README.md", "> 🌐 **English** · [Українська](README.ua.md)\n")
        self.write("README.ua.md", "> 🌐 [English](README.md) · **Українська**\n")

    def test_consistent_tree_passes(self) -> None:
        self.write_pair("[Ukrainian](page.md#shared)\n")
        self.write_root_readmes()
        self.assertEqual(check_docs.check(self.root), [])

    def test_broken_relative_link_is_reported(self) -> None:
        self.write_pair("[Missing](../ua/missing.md)\n")
        problems = check_docs.check(self.root)
        self.assertTrue(any("broken link target" in problem for problem in problems))

    def test_missing_fragment_is_reported(self) -> None:
        self.write_pair("[Bad anchor](../ua/page.md#nowhere)\n")
        problems = check_docs.check(self.root)
        self.assertTrue(any("missing anchor #nowhere" in problem for problem in problems))

    def test_heading_slug_counts_as_anchor(self) -> None:
        self.write_pair("[Heading](../ua/page.md#спільне)\n")
        self.assertEqual(check_docs.check(self.root), [])

    def test_missing_language_switcher_is_reported(self) -> None:
        self.write("docs/en/page.md", "\n# Page\n\n<a id=\"shared\"></a>\n")
        self.write(
            "docs/ua/page.md",
            UA_SWITCHER + "\n# Сторінка\n\n<a id=\"shared\"></a>\n",
        )
        problems = check_docs.check(self.root)
        self.assertTrue(
            any("language switcher does not link" in problem for problem in problems)
        )

    def test_missing_counterpart_is_reported(self) -> None:
        self.write("docs/en/page.md", EN_SWITCHER + "\n# Page\n")
        problems = check_docs.check(self.root)
        self.assertTrue(
            any("missing Ukrainian counterpart" in problem for problem in problems)
        )

    def test_english_anchor_missing_in_ukrainian_page_is_reported(self) -> None:
        self.write("docs/en/page.md", EN_SWITCHER + '\n# Page\n\n<a id="extra"></a>\n')
        self.write("docs/ua/page.md", UA_SWITCHER + "\n# Сторінка\n")
        problems = check_docs.check(self.root)
        self.assertTrue(any("missing anchors" in problem for problem in problems))
        self.assertTrue(any("#extra" in problem for problem in problems))

    def test_code_blocks_and_external_links_are_ignored(self) -> None:
        self.write_pair(
            "```sh\n[not a link](missing.md)\n```\n\n"
            "`[inline](missing.md)`\n\n"
            "[site](https://example.com/missing)\n"
        )
        self.assertEqual(check_docs.check(self.root), [])

    def test_missing_image_is_reported(self) -> None:
        self.write_pair("![diagram](images/missing.png)\n")
        problems = check_docs.check(self.root)
        self.assertTrue(any("broken image target" in problem for problem in problems))

    def test_wrong_letter_case_is_reported(self) -> None:
        self.write("docs/en/extra.md", EN_EXTRA_SWITCHER + "\n# Extra\n")
        self.write("docs/ua/extra.md", UA_EXTRA_SWITCHER + "\n# Extra\n")
        self.write_pair("[Extra](EXTRA.md) and ![img](extra.MD)\n")
        problems = check_docs.check(self.root)
        # A case-sensitive filesystem calls these broken; Windows, where the
        # file exists with another case, reports the letter case explicitly.
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("EXTRA.md", problems[0] + problems[1])
        self.assertIn("extra.MD", problems[0] + problems[1])

    def test_exists_exact_requires_matching_case(self) -> None:
        self.write("docs/en/File.md", "# File\n")
        self.assertTrue(check_docs.exists_exact(self.root / "docs/en/File.md", self.root))
        self.assertFalse(check_docs.exists_exact(self.root / "docs/en/file.md", self.root))
        self.assertFalse(check_docs.exists_exact(self.root / "DOCS/en/File.md", self.root))

    def test_root_readmes_are_mirrored(self) -> None:
        self.write_pair()
        self.write_root_readmes()
        (self.root / "README.ua.md").unlink()
        problems = check_docs.check(self.root)
        self.assertTrue(
            any("missing Ukrainian counterpart README.ua.md" in problem for problem in problems)
        )


if __name__ == "__main__":
    unittest.main()
