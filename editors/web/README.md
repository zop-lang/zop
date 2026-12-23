# Highlight Zop on the web

Run `./prepare.sh` here, then open `index.html` in a browser. The script
checks the font and its two license files against pinned SHA-256 digests.
Keep all three files in `font/` when you distribute the page.

For a code block on another page, copy `zop.css` and `font/` together.

```html
<link rel="stylesheet" href="zop.css">
<pre data-palette="dark"><code class="language-zop">fn answer -> i64
    42</code></pre>
```

[Geist Mono Highlight](https://geist-mono-highlight.vercel.app/) infers
colors from nearby characters. Use `--theme` (0 to 6) and `--depth` (0 to
100) to adjust color and weight. The page edits plain text locally. It
never compiles or executes it. For name-aware highlighting in an editor,
use [zop-lsp](../lsp).
