"""Packs the built demo and the Koharu model into one HTML file (run `pnpm build:demo` first)."""
import base64, gzip, pathlib, re, sys

here = pathlib.Path(__file__).resolve().parent
dist = here.parent / "dist-demo"
html = (dist / "index.html").read_text()
script = next((dist / "assets").glob("*.js")).read_text().replace("</script", "<\\/script")
model = (here / "../../../characters/koharu/model.vrm").resolve().read_bytes()
packed = base64.b64encode(gzip.compress(model, 9, mtime=0)).decode()
html = re.sub(r'<script type="module"[^>]*></script>\s*', "", html)
tail = f'<script type="application/octet-stream" id="model">{packed}</script>\n<script type="module">{script}</script>\n</body>'
html = html.replace("</body>", tail)
out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else dist / "dialogue-demo.html")
out.write_text(html)
# The same page without the document wrapper, for hosts that add their own.
(out.parent / "dialogue-demo.fragment.html").write_text(
    re.sub(r"<!doctype html>\s*|</?(?:html|head|body)(?: [^>]*)?>\s*|<meta (?:charset|name=\"viewport\")[^>]*>\s*", "", html[: html.index('<script type="application/octet-stream"')])
    + html[html.index('<script type="application/octet-stream"') :].replace("</body>", "").replace("</html>", "")
)
print(out, round(out.stat().st_size / 1e6, 1), "MB")
