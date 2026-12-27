"""Bundle the standalone design lab with local images. Only Python 3 is required."""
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


def build():
    paths = [ROOT / "ui/a5.png"]
    for folder, pattern in (("photos", "*.webp"), ("shots", "*.jpg")):
        paths.extend(sorted((ROOT / folder).glob(pattern)))
    assets = {p.relative_to(ROOT).as_posix(): inline(p) for p in paths}
    html = embed(text("index.html"), 'href="ui/a5.png"', f'href="{assets["ui/a5.png"]}"')
    css = text("ui/xuan.css")
    html = embed(html, '<link rel="stylesheet" href="ui/xuan.css">', f"<style>\n{css}</style>")
    scripts = [f"window.XUAN_FILES={dumps(assets, separators=(',', ':'))};"]
    for stem in ("library", "icons", "app"):
        path = f"ui/{stem}.js"
        html = embed(html, f'  <script defer src="{path}"></script>\n', "")
        scripts.append(text(path))
    code = "\n".join("<script>\n" + script.replace("</script", r"<\/script") + "\n</script>" for script in scripts)
    html = embed(html, "</body>", code + "\n</body>")
    target = ROOT / "offline" / "Xuan.html"
    target.parent.mkdir(exist_ok=True)
    target.write_bytes(html.encode("utf-8"))
    print(f"{target} | {len(paths)} images | {target.stat().st_size / 1048576:.1f} MiB")


if __name__ == "__main__":
    build()
