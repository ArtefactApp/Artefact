#!/usr/bin/env python3
"""Builds rust-app/app/assets/i18n/<tag>.tsv from the Kotlin app's res/values*/strings.xml.

Only the keys the Rust code asks for are written: every `tr("key")`, `trf("key", ...)`,
`plural("key", n)` and `tr_opt("key")` in rust-app/app/src. Run it after adding a key:

    python3 rust-app/tools/gen_i18n.py

A line is `key<TAB>text` (text escaped: backslash, newline, tab). A plural is
`key#one`, `key#few`, ... `key#other`. Android placeholders (%1$s, %d) are kept as they are.
"""
import re, sys, pathlib
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[2]
RES = ROOT / "android/app/src/main/res"
SRC = ROOT / "rust-app/app/src"
OUT = ROOT / "rust-app/app/assets/i18n"
LANGS = {"en": "values", "ar": "values-ar", "de": "values-de", "es": "values-es", "fr": "values-fr",
         "it": "values-it", "pt": "values-pt", "pt-BR": "values-pt-rBR", "ru": "values-ru",
         "tr": "values-tr", "vi": "values-vi", "zh-CN": "values-zh-rCN"}

CALL = re.compile(r'\b(?:tr|trf|plural|tr_opt|tk)\(\s*"([a-z0-9_]+)"')


def used_keys():
    keys = set()
    for p in SRC.rglob("*.rs"):
        if p.name == "i18n.rs":
            continue
        keys.update(CALL.findall(p.read_text(encoding="utf-8", errors="ignore")))
    return keys


def unescape(s):
    s = s.strip()
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"':
        s = s[1:-1]
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "n":
                out.append("\n")
            elif n == "t":
                out.append("\t")
            elif n == "u" and i + 5 < len(s) + 0 and re.fullmatch(r"[0-9a-fA-F]{4}", s[i + 2:i + 6]):
                out.append(chr(int(s[i + 2:i + 6], 16)))
                i += 6
                continue
            else:
                out.append(n)
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def text_of(el):
    return unescape("".join(el.itertext()))


def load(tag):
    path = RES / LANGS[tag] / "strings.xml"
    strings, plurals = {}, {}
    elements = list(ET.parse(path).getroot())
    # The Kotlin app keeps the QR screen's words in a file of their own.
    extra = path.with_name("qr_tools.xml")
    if extra.exists():
        elements += list(ET.parse(extra).getroot())
    for el in elements:
        name = el.get("name")
        if el.tag == "string":
            strings[name] = text_of(el)
        elif el.tag == "plurals":
            for item in el.findall("item"):
                plurals[f"{name}#{item.get('quantity')}"] = text_of(item)
    return strings, plurals


def esc(s):
    return s.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


def load_extra():
    """tools/rs_strings.tsv: `rs_key<TAB>en<TAB>ar<TAB>de<TAB>es<TAB>fr<TAB>it<TAB>pt<TAB>pt-BR<TAB>ru<TAB>tr<TAB>vi<TAB>zh-CN`
    for the app's own words that the Kotlin app has no key for."""
    out = {}
    path = pathlib.Path(__file__).with_name("rs_strings.tsv")
    if path.exists():
        for ln in path.read_text(encoding="utf-8").splitlines():
            if not ln.strip() or ln.startswith("#"):
                continue
            c = ln.split(chr(9))
            if len(c) != 13:
                sys.exit(f"rs_strings.tsv: {c[0]} has {len(c) - 1} columns, want 12")
            out[c[0]] = dict(zip(LANGS, c[1:]))
    return out


def main():
    extra = load_extra()
    keys = sorted(used_keys())
    OUT.mkdir(parents=True, exist_ok=True)
    missing = []
    for tag in LANGS:
        strings, plurals = load(tag)
        lines = []
        for k in keys:
            if k in extra:
                lines.append(f"{k}{chr(9)}{esc(extra[k][tag])}")
            elif k in strings:
                lines.append(f"{k}\t{esc(strings[k])}")
            else:
                found = [(q, v) for q, v in plurals.items() if q.startswith(k + "#")]
                if not found and tag == "en" and k not in extra:
                    missing.append(k)
                lines.extend(f"{q}\t{esc(v)}" for q, v in sorted(found))
        (OUT / f"{tag}.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    if missing:
        print("keys not in values/strings.xml:", ", ".join(missing), file=sys.stderr)
        sys.exit(1)
    print(f"{len(keys)} keys, {len(LANGS)} languages")


main()
