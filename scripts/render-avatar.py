#!/usr/bin/env python3
"""Make a private, self-contained instance card from a profile and PNG."""
import argparse
import base64
import html
import json
import os
from pathlib import Path
import re
import struct
import sys


SHAPES = {"square": "0", "rounded": "18%", "circle": "50%"}
FIELDS = {"version", "name", "personality", "alt", "accent", "shape"}


def read_asset(path, limit):
    if path.is_symlink() or not path.is_file():
        raise ValueError
    with path.open("rb") as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError
    return data


def render(directory):
    profile = json.loads(read_asset(directory / "profile.json", 4096).decode("utf-8"))
    if (not isinstance(profile, dict) or set(profile) != FIELDS
            or type(profile["version"]) is not int or profile["version"] != 1):
        raise ValueError

    def label(field, limit):
        value = profile[field]
        if (not isinstance(value, str) or not value.strip()
                or not value.isprintable() or len(value) > limit):
            raise ValueError
        return html.escape(value.strip())

    name = label("name", 32)
    personality = label("personality", 160)
    alt = label("alt", 200)
    accent = label("accent", 7)
    shape = label("shape", 7)
    if not re.fullmatch(r"#[0-9A-Fa-f]{6}", accent) or shape not in SHAPES:
        raise ValueError

    image = read_asset(directory / "avatar.png", 8 * 1024 * 1024)
    if len(image) < 33 or not image.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"):
        raise ValueError
    width, height = struct.unpack(">II", image[16:24])
    if width != height or not 1 <= width <= 4096:
        raise ValueError
    portrait = base64.b64encode(image).decode("ascii")
    return f"""<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>{name}</title>
<style>
  * {{ box-sizing: border-box }}
  body {{ margin:0; min-height:100vh; display:grid; place-items:center; padding:6vw;
         font: 1rem/1.45 system-ui,sans-serif; background:#101117; color:#faf8f3 }}
  main {{ width:min(100%,50rem); display:grid; align-items:center;
         grid-template-columns: 40% minmax(0,1fr); gap:clamp(2rem,5vw,4rem) }}
  img {{ display:block; width:100%; border-radius:{SHAPES[shape]} }}
  section {{ overflow-wrap:anywhere; min-width:0 }}
  section::before {{ content:""; display:block; width:2.75rem; height:.32rem;
                    border-radius:1rem; background:{accent} }}
  h1 {{ margin:.24em 0; font-size:clamp(2.6rem,7vw,5.6rem); line-height:1.05;
       letter-spacing:-.05em; font-weight:750 }}
  p {{ margin:0; font-size:clamp(1.1rem,2.4vw,1.5rem); color:#d5d4d7 }}
  @media(max-width:38rem) {{
    main {{ grid-template-columns:minmax(0,1fr); max-width:22rem }}
    img {{ max-width:15rem }}
  }}
</style>
<main>
  <img alt="{alt}" src="data:image/png;base64,{portrait}">
  <section><h1>{name}</h1><p>{personality}</p></section>
</main>
</html>
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="private instance profile directory")
    args = parser.parse_args()
    try:
        card = render(args.directory)
        destination = args.directory / "profile.html"
        with open(destination, "x", encoding="utf-8",
                  opener=lambda path, flags: os.open(path, flags, 0o600)) as output:
            output.write(card)
    except FileExistsError:
        sys.exit("profile.html already exists. Move it aside before rendering again.")
    except (OSError, ValueError, RecursionError):
        sys.exit("Cannot build the card. Check the profile, portrait and directory permissions.")


if __name__ == "__main__":
    main()
