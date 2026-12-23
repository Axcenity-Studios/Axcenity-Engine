"""Builds guides/*.html from the fragments in src/ (see guides/README.md).

Each src/<slug>.html starts with a header block of `key: value` lines, a line
`---`, then the article body. Shorthands in the body:
  [[shot NAME | alt text | caption]]  -> a wide figure of images/NAME.webp
  <h2>Title</h2>                      -> gets an id and a # anchor, listed in the TOC
  <pre class="luau">...</pre>         -> a .doc-code block, Luau highlighted
  <pre class="text">...</pre>         -> a .doc-code block, plain
"""

import html
import re
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
OUT = Path(sys.argv[1])  # the engine's guides/ folder

ORDER = [
    "scripting",
    "visual-scripting",
    "animation",
    "rigging-and-ik",
    "state-machines",
    "sequencer-and-film",
    "materials",
    "terrain",
    "weathering-and-breakage",
    "ui-designer",
    "character-studio",
    "collaborate",
]

KEYWORDS = set(
    "and break do else elseif end false for function if in local nil not or repeat return then true until while continue export type typeof".split()
)
LITERALS = {"true", "false", "nil"}
BUILTINS = set(
    "print warn error assert pcall xpcall type typeof tostring tonumber pairs ipairs next select unpack require game world workspace script task math string table coroutine os Instance Vector3 Vector2 Transform Color Span2 Span CFrame Color3 UDim2 UDim Enum TweenInfo BrickColor NumberSequence ColorSequence Ray RaycastParams".split()
)


def highlight(code: str) -> str:
    out = []
    i = 0
    n = len(code)
    prev_nonspace = ""
    while i < n:
        c = code[i]
        if code.startswith("--", i):
            j = code.find("\n", i)
            j = n if j == -1 else j
            out.append(f'<span class="luau-comment">{html.escape(code[i:j])}</span>')
            i = j
            continue
        if c in "\"'":
            j = i + 1
            while j < n and code[j] != c and code[j] != "\n":
                if code[j] == "\\":
                    j += 1
                j += 1
            j = min(j + 1, n)
            out.append(f'<span class="luau-string">{html.escape(code[i:j])}</span>')
            prev_nonspace = c
            i = j
            continue
        if c.isdigit():
            m = re.match(r"\d+(\.\d+)?", code[i:])
            out.append(f'<span class="luau-number">{m.group(0)}</span>')
            i += len(m.group(0))
            prev_nonspace = "0"
            continue
        if c.isalpha() or c == "_":
            m = re.match(r"[A-Za-z_][A-Za-z0-9_]*", code[i:])
            word = m.group(0)
            after_member = prev_nonspace in (".", ":")
            if word in LITERALS:
                out.append(f'<span class="luau-literal">{word}</span>')
            elif word in KEYWORDS:
                out.append(f'<span class="luau-keyword">{word}</span>')
            elif word in BUILTINS and not after_member:
                out.append(f'<span class="luau-builtin">{word}</span>')
            else:
                out.append(word)
            i += len(word)
            prev_nonspace = "a"
            continue
        out.append(html.escape(c))
        if not c.isspace():
            prev_nonspace = c
        i += 1
    return "".join(out)


def slugify(text: str) -> str:
    text = re.sub(r"<[^>]+>", "", text).lower()
    text = re.sub(r"[^a-z0-9 -]", "", text)
    return re.sub(r"\s+", "-", text.strip())


def read(slug):
    raw = (HERE / "src" / f"{slug}.html").read_text()
    head, body = raw.split("\n---\n", 1)
    meta = {}
    for line in head.strip().splitlines():
        key, value = line.split(":", 1)
        meta[key.strip()] = value.strip()
    return meta, body


def expand(body: str, slug: str) -> tuple[str, list]:
    def shot(m):
        name, alt, caption = [p.strip() for p in m.group(1).split("|")]
        path = OUT / "images" / f"{name}.webp"
        w, h = Image.open(path).size
        return (
            f'<figure class="doc-figure guide-wide">\n'
            f'  <a href="images/{name}.webp"><img src="images/{name}.webp" alt="{html.escape(alt)}" width="{w}" height="{h}" loading="lazy"></a>\n'
            f'  <figcaption class="doc-caption"><span class="doc-caption-label">Engine capture</span> {caption}</figcaption>\n'
            f"</figure>"
        )

    body = re.sub(r"\[\[shot (.+?)\]\]", shot, body, flags=re.S)

    def step(m):
        name, alt = [p.strip() for p in m.group(1).split("|")]
        path = OUT / "images" / f"{name}.webp"
        if not path.exists():
            print("  no picture for step", name)
            return ""
        w, h = Image.open(path).size
        return (
            f'<figure class="doc-figure guide-step">'
            f'<a href="images/{name}.webp"><img src="images/{name}.webp" alt="{html.escape(alt)}" width="{w}" height="{h}" loading="lazy"></a>'
            f"</figure>"
        )

    body = re.sub(r"\[\[step (.+?)\]\]", step, body, flags=re.S)

    def video(m):
        name, alt, caption = [p.strip() for p in m.group(1).split("|")]
        poster = OUT / "videos" / f"{name}.webp"
        if not poster.exists():
            print("  no video", name)
            return ""
        w, h = Image.open(poster).size
        return (
            f'<figure class="doc-figure guide-wide guide-video">\n'
            f'  <video controls muted playsinline preload="none" poster="videos/{name}.webp" width="{w}" height="{h}" aria-label="{html.escape(alt)}">'
            f'<source src="videos/{name}.mp4" type="video/mp4"></video>\n'
            f'  <figcaption class="doc-caption"><span class="doc-caption-label">Video</span> {caption}</figcaption>\n'
            f"</figure>"
        )

    body = re.sub(r"\[\[video (.+?)\]\]", video, body, flags=re.S)

    def luau(m):
        return f'<div class="doc-code"><pre tabindex="0"><code class="language-luau">{highlight(html.unescape(m.group(1)).strip(chr(10)))}</code></pre></div>'

    body = re.sub(r'<pre class="luau">(.*?)</pre>', luau, body, flags=re.S)

    def plain(m):
        return f'<div class="doc-code"><pre tabindex="0"><code>{m.group(1).strip(chr(10))}</code></pre></div>'

    body = re.sub(r'<pre class="text">(.*?)</pre>', plain, body, flags=re.S)

    toc = []
    used = set()

    def heading(m):
        level, inner = m.group(1), m.group(2)
        hid = slugify(inner)
        base, k = hid, 1
        while hid in used:
            hid = f"{base}-{k}"
            k += 1
        used.add(hid)
        if level == "2":
            toc.append((hid, re.sub(r"<[^>]+>", "", inner)))
        return f'<h{level} id="{hid}">{inner}<a class="doc-anchor" href="#{hid}" aria-label="Link to this section">#</a></h{level}>'

    body = re.sub(r"<h([23])>(.*?)</h\1>", heading, body)
    return body, toc


def page(slug, meta, body, toc, prev, nxt):
    t = html.escape(meta["title"])
    items = "\n".join(f'        <li><a href="#{hid}">{html.escape(text)}</a></li>' for hid, text in toc)
    metas = []
    for key, label in (("time", "Time"), ("level", "Level"), ("sample", "Sample to open"), ("where", "Where")):
        if key in meta:
            metas.append(f"      <li>{label}: <strong>{meta[key]}</strong></li>")
    pager = []
    if prev:
        pager.append(
            f'    <a class="docs-pager-link docs-pager-prev" href="{prev[0]}.html"><span>Previous</span><strong>{html.escape(prev[1])}</strong></a>'
        )
    if nxt:
        pager.append(
            f'    <a class="docs-pager-link docs-pager-next" href="{nxt[0]}.html"><span>Next</span><strong>{html.escape(nxt[1])}</strong></a>'
        )
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{t} · Axcenity Guides</title>
  <meta name="description" content="{html.escape(meta['description'])}">
  <link rel="stylesheet" href="guides.css">
</head>
<body>
<header class="guide-site">
  <a href="index.html">Axcenity Guides</a>
  <span>Axcenity Engine is in alpha: things move fast.</span>
</header>
<main class="guide-main">
  <article id="docs-article" class="docs-article" aria-labelledby="docs-title">
    <nav class="docs-crumbs" aria-label="Breadcrumbs">
      <ol>
        <li><a href="index.html">Guides</a></li>
        <li>{html.escape(meta['group'])}</li>
        <li aria-current="page">{t}</li>
      </ol>
    </nav>
    <h1 id="docs-title" class="headline">{t}</h1>
    <p class="guide-lede">{meta['lede']}</p>
    <ul class="guide-meta">
{chr(10).join(metas)}
    </ul>
    <nav class="guide-toc" aria-labelledby="toc-title">
      <h2 id="toc-title">On this page</h2>
      <ol>
{items}
      </ol>
    </nav>
    <div class="doc-prose">
{body.strip()}
    </div>
    <nav class="docs-pager" aria-label="Previous and next guide">
{chr(10).join(pager)}
    </nav>
    <p class="guide-footer">Screenshots are real captures of the Axcenity editor, drawn by its own renderer. Menu names and buttons are written as they appear in the editor. Found something out of date? The guide lives in the engine repository at <code>guides/{slug}.html</code>.</p>
  </article>
</main>
</body>
</html>
"""


def first_shot(slug):
    m = re.search(r"\[\[shot ([^ |]+)", (HERE / "src" / f"{slug}.html").read_text())
    return m.group(1) if m else None


def index(metas, slugs):
    groups = []
    for slug in slugs:
        g = metas[slug][0]["group"]
        if g not in [x[0] for x in groups]:
            groups.append((g, []))
        dict(groups)[g].append(slug)
    sections = []
    for g, members in groups:
        cards = []
        for slug in members:
            meta = metas[slug][0]
            shot = first_shot(slug)
            w, h = Image.open(OUT / "images" / f"{shot}.webp").size
            text = re.split(r"(?<=[.!?]) ", re.sub(r"<[^>]+>", "", meta["lede"]))[0]
            cards.append(
                f'''      <li>
        <a class="guide-card" href="{slug}.html">
          <img src="images/{shot}.webp" alt="" width="{w}" height="{h}" loading="lazy">
          <span class="guide-card-body">
            <span class="guide-card-title">{html.escape(meta["title"])}</span>
            <span class="guide-card-text">{text}</span>
            <span class="guide-card-text">{meta["time"]} · {meta["level"]}</span>
          </span>
        </a>
      </li>'''
            )
        sid = slugify(g)
        sections.append(
            f'''    <h2 id="{sid}" class="guide-section-title">{html.escape(g)}</h2>
    <ul class="guide-cards" aria-labelledby="{sid}">
{chr(10).join(cards)}
    </ul>'''
        )
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Axcenity Guides</title>
  <meta name="description" content="Step-by-step guides with real screenshots for Axcenity Engine's bigger tools: scripting, Blocks, animation, rigging, state machines, the Sequencer, materials, terrain, the UI Designer, Character Studio and Collaborate.">
  <link rel="stylesheet" href="guides.css">
</head>
<body>
<header class="guide-site">
  <a href="index.html">Axcenity Guides</a>
  <span>Axcenity Engine is in alpha: things move fast.</span>
</header>
<main class="guide-main">
  <article id="docs-article" class="docs-article" aria-labelledby="docs-title">
    <h1 id="docs-title" class="headline">Guides</h1>
    <p class="guide-lede">Step-by-step walkthroughs of Axcenity's bigger tools, with real screenshots of the editor. Each guide opens a sample project, explains the few ideas you need, then builds something small you can play.</p>
    <aside class="guide-note" data-kind="tip">
      <p class="guide-note-title">New to Axcenity?</p>
      <p>Start with <a href="scripting.html">Scripting</a> or, if you'd rather not type code, <a href="visual-scripting.html">Blocks and the Graph view</a>. The animation guides build on each other in order: Animation, then Rigging and IK, then State machines.</p>
    </aside>
{chr(10).join(sections)}
    <p class="guide-footer">Screenshots are real captures of the Axcenity editor, drawn by its own renderer. The guides live in the engine repository's <code>guides/</code> folder.</p>
  </article>
</main>
</body>
</html>
"""


def main():
    metas = {slug: read(slug) for slug in ORDER if (HERE / "src" / f"{slug}.html").exists()}
    slugs = [s for s in ORDER if s in metas]
    for k, slug in enumerate(slugs):
        meta, body = metas[slug]
        body, toc = expand(body, slug)
        prev = (slugs[k - 1], metas[slugs[k - 1]][0]["title"]) if k > 0 else None
        nxt = (slugs[k + 1], metas[slugs[k + 1]][0]["title"]) if k + 1 < len(slugs) else None
        (OUT / f"{slug}.html").write_text(page(slug, meta, body, toc, prev, nxt))
        print("wrote", slug)
    (OUT / "index.html").write_text(index(metas, slugs))
    print("wrote index")


if __name__ == "__main__":
    main()
