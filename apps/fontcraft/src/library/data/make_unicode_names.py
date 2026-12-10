#!/usr/bin/env python3
"""Writes unicode-names.txt.gz, the character names the Glyphs tab shows and searches.

Usage: make_unicode_names.py UnicodeData.txt unicode-names.txt.gz

UnicodeData.txt comes from https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
(Unicode 18.0.0 when this was written; the version is in ATTRIBUTION.md).

Output lines, sorted by code point:
  XXXX NAME            one character
  XXXX..YYYY PREFIX*   a range named PREFIX followed by the code point in hex
Characters without a name (controls) and the unnamed ranges (private use, surrogates) are left out.
Hangul syllable names are derived in code from the Jamo short names, as the standard says.
"""
import gzip
import re
import sys

# The range entries of UnicodeData.txt that have derived names, by their label.
PATTERNS = [
    (re.compile(r"^CJK Ideograph"), "CJK UNIFIED IDEOGRAPH-*"),
    (re.compile(r"^Tangut Ideograph"), "TANGUT IDEOGRAPH-*"),
    (re.compile(r"^Jurchen Character$"), "JURCHEN CHARACTER-*"),
    (re.compile(r"^Seal Character$"), "SMALL SEAL CHARACTER-*"),
]
SKIPPED = re.compile(r"^(Hangul Syllable|Non Private Use High Surrogate|Private Use High Surrogate|Low Surrogate|Private Use|Plane \d+ Private Use)$")


def main(source, target):
    out = []
    first = None
    for line in open(source, encoding="utf-8"):
        fields = line.split(";")
        code, name = int(fields[0], 16), fields[1]
        if name.endswith(", First>"):
            first = code
            continue
        if name.endswith(", Last>"):
            label = name[1:-len(", Last>")]
            if SKIPPED.match(label):
                continue
            for pattern, derived in PATTERNS:
                if pattern.match(label):
                    out.append((first, f"{first:04X}..{code:04X} {derived}"))
                    break
            else:
                sys.exit(f"unknown range: {label}")
            continue
        if name.startswith("<"):
            continue
        out.append((code, f"{code:04X} {name}"))
    out.sort()
    text = "\n".join(line for _, line in out) + "\n"
    with open(target, "wb") as file:
        # mtime 0 keeps the output the same on every run.
        file.write(gzip.compress(text.encode("utf-8"), 9, mtime=0))


if __name__ == "__main__":
    main(*sys.argv[1:3])
