"""Bundle the standalone design lab with local images. Only Python 3 is required."""
from argparse import ArgumentParser
from base64 import b64encode
from json import dumps
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TYPES = {".png": "image/png", ".jpg": "image/jpeg", ".webp": "image/webp"}


def inline(path):
    value = b64encode(path.read_bytes()).decode("ascii")
    return f"data:{TYPES[path.suffix]};base64,{value}"


def text(name):
    return (ROOT / name).read_text(encoding="utf-8")


def embed(html, token, content):
    if html.count(token) != 1:
        raise ValueError(f"Expected exactly one location for {token}")
    return html.replace(token, content)


def build(menu=False):
    page = "menu.html" if menu else "index.html"
    stylesheet = "menu/style.css" if menu else "ui/xuan.css"
    entry = "menu/main.js" if menu else "ui/app.js"
    output = "Xuan-Menu.html" if menu else "Xuan.html"

    paths = [ROOT / "ui/a5.png", *sorted((ROOT / "photos").glob("*.webp"))]
    if not menu:
        paths.extend(sorted((ROOT / "shots").glob("*.jpg")))
    assets = {p.relative_to(ROOT).as_posix(): inline(p) for p in paths}
    html = embed(text(page), 'href="ui/a5.png"', f'href="{assets["ui/a5.png"]}"')
    html = embed(html, f'<link rel="stylesheet" href="{stylesheet}">', f"<style>\n{text(stylesheet)}\n</style>")
    scripts = [f"window.XUAN_FILES={dumps(assets, separators=(',', ':'))};"]
    for path in ("ui/library.js", "ui/icons.js", entry):
        html = embed(html, f'  <script defer src="{path}"></script>\n', "")
        scripts.append(text(path))
    code = "\n".join("<script>\n" + script.replace("</script", r"<\/script") + "\n</script>" for script in scripts)
    html = embed(html, "</body>", code + "\n</body>")
    target = ROOT / "offline" / output
    target.parent.mkdir(exist_ok=True)
    target.write_bytes(html.encode("utf-8"))
    print(f"{target} | {len(paths)} images | {target.stat().st_size / 1048576:.1f} MiB")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--menu", action="store_true", help="Build the menu interaction study")
    build(parser.parse_args().menu)
