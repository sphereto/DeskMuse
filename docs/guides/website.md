# The website

`website/` is the page at `deskmuse.pages.dev`: plain HTML, CSS and JavaScript. There is nothing to build when
you put it online: the one built file, the moving Koharu, is in the repository.

- Look at it: `python -m http.server 5301 --directory website`, then open `http://localhost:5301`.
- The download button asks GitHub for the newest release with a `-setup.exe`. Until there is one it links to GitHub.
- Her answers and the lines of her personalities are copied from the app. Change them here when they change there.
- Answers in **Good questions** must stay true. Check them when the app changes.
- `_headers` sets the security rules. They allow no inline scripts or styles and no other site than `api.github.com`.
  `blob:` is there for the textures of her model.

## The moving Koharu

The page starts with still pictures. Then `site.js` loads `live/koharu.min.js` (about 210 KB over the network) and
`live/koharu.bin` (1.6 MB), and she comes to life in every `data-koharu` box. It is the app's own character code
(`packages/stage/src/website.ts` uses `vrm.ts`, `idle.ts`, `dance.ts`, `loom.ts` and so on), so she moves as in the app.

The pictures stay, and nothing big is loaded, without a graphics card, with reduced motion, with data saving or on a
slow connection. If she turns out slow, the pictures come back. **Pause Koharu** stops all movement.

- Try her on a computer without a graphics card: `http://localhost:5301/?live=force`.
- After changing how she moves or looks: `pnpm --filter @companion/stage build:website`.
- After changing her model: `pip install pillow==11.3.0`, then `python scripts/web_model.py`.
- After changing `FRAMES` in `website.ts`, the still pictures no longer line up: take new ones from her canvas.

## Putting it online (once)

Cloudflare Pages, free, without a card:

1. Sign up at `dash.cloudflare.com`, then **Workers & Pages → Create application → Pages → Connect to Git**.
2. Choose GitHub and allow only this repository.
3. Project name: `deskmuse`. That becomes the address, `deskmuse.pages.dev`.
4. Production branch: `main`. Framework: none. Build command: empty. Build output directory: `website`.
5. **Save and Deploy**.

From then on every push to `main` updates the site. If the address turns out different, or a real domain comes later,
replace `deskmuse.pages.dev` in `website/index.html`, `robots.txt` and `sitemap.xml`.
