"""Check Android translation coverage and placeholder consistency.

Usage: python tools/i18n/check.py vi
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "android/app/src/main/res"


def resources(path: Path) -> dict[str, tuple[str, str]]:
    root = ET.parse(path).getroot()
    result = {}
    for node in root:
        name = node.attrib.get("name")
        if not name or node.tag not in {"string", "plurals", "string-array"}:
            continue
        value = " ".join((item.text or "") for item in node.iter() if item is not node)
        result[name] = (node.tag, value)
    return result


def placeholders(text: str) -> set[str]:
    return set(re.findall(r"%(?:\d+\$)?[0-9.]*[a-zA-Z]", text))


def main(language: str) -> int:
    source = resources(ROOT / "values/strings.xml")
    target_path = ROOT / f"values-{language}/strings.xml"
    if not target_path.is_file():
        print(f"Translation file not found: {target_path}", file=sys.stderr)
        return 2

    target = resources(target_path)
    missing = sorted(source.keys() - target.keys())
    wrong_types = sorted(name for name in source.keys() & target.keys() if source[name][0] != target[name][0])
    bad_placeholders = sorted(
        name for name in source.keys() & target.keys()
        if placeholders(source[name][1]) != placeholders(target[name][1])
    )

    print(f"{language}: {len(target) - len(wrong_types)} / {len(source)} resources translated")
    if missing:
        print(f"Missing ({len(missing)}): " + ", ".join(missing))
    if wrong_types:
        print("Resource type mismatches: " + ", ".join(wrong_types))
    if bad_placeholders:
        print("Placeholder mismatches: " + ", ".join(bad_placeholders))
    return 1 if missing or wrong_types or bad_placeholders else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python tools/i18n/check.py <language-tag>")
    raise SystemExit(main(sys.argv[1]))
