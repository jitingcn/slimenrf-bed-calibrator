from pathlib import Path

PROJECT_ROOT = Path(__file__).parents[1]


def test_readme_language_versions_link_to_each_other() -> None:
    english = PROJECT_ROOT.joinpath("README.md").read_text(encoding="utf-8")
    chinese = PROJECT_ROOT.joinpath("README_zh.md").read_text(encoding="utf-8")

    assert "[简体中文](README_zh.md)" in english
    assert "[English](README.md)" in chinese
