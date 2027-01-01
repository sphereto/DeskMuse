# The website

`website/` is the page at `getdeskmuse.pages.dev`: plain HTML, CSS and JavaScript. There is nothing to build when
you put it online: the one built file, the moving Koharu, is in the repository.

- Look at it: `python -m http.server 5301 --directory website`, then open `http://localhost:5301`.
- The download button asks GitHub for the newest release with a `-setup.exe`. Until there is one it links to GitHub.
- Her answers and the lines of her personalities are copied from the app. Change them here when they change there.
- Answers in **Good questions** must stay true. Check them when the app changes.
- `_headers` sets the security rules. They allow no inline scripts or styles and no other site than `api.github.com`.
  `blob:` is there for the textures of her model.

## The loading screen

White paper (`img/paper.webp`), the name and a percentage. The percentage is real: fonts and first picture, then how much
of Koharu has arrived. It takes 1.1 seconds at least and about 5 at most (`SHORTEST_S`, `LONGEST_MS` in `site.js`); what is
missing then comes in behind. `intro()` is the way into the page. With reduced motion it only fades. Without JavaScript
there is no loading screen, and if `site.js` fails to load it leaves by itself after 9 seconds.

## The moving Koharu

Behind the loading screen the page has still pictures. `site.js` loads `live/koharu.min.js` (about 250 KB over the network) and
`live/koharu.bin` (1.6 MB), and she comes to life in every `data-koharu` box. It is the app's own character code
(`packages/stage/src/website.ts` uses `vrm.ts`, `idle.ts`, `dance.ts`, `loom.ts` and so on), so she moves as in the app.

The pictures stay, and nothing big is loaded, without a graphics card, with reduced motion, with data saving or on a
slow connection. If she turns out slow, the pictures come back. **Pause Koharu** stops all movement.

- Try her on a computer without a graphics card: `http://localhost:5301/?live=force`.
- After changing how she moves or looks: `pnpm --filter @companion/stage build:website`.
- After changing her model: `pip install pillow==11.3.0`, then `python scripts/web_model.py`.
- After changing `FRAMES` in `website.ts`, the still pictures no longer line up: take new ones from her canvas.

Under "Ask her something" she answers in the app's 3D words (`packages/stage/src/website-words.ts` runs
`@companion/dialogue`). Beside her on a computer; above her on a phone, where they land on the list (`data-ledge`). The
bubble with the same answer is hidden meanwhile and comes back after, and is all there is with still pictures or on pause.

## Putting it online (once)

Cloudflare Pages, free, without a card:

1. Sign up at `dash.cloudflare.com`, then **Workers & Pages → Create application → Pages → Connect to Git**.
2. Choose GitHub and allow only this repository.
3. Project name: `getdeskmuse` (`deskmuse` was taken). That becomes the address, `getdeskmuse.pages.dev`.
4. Production branch: `main`. Framework: none. Build command: empty. Build output directory: `website`.
5. **Save and Deploy**.

From then on every push to `main` updates the site. If the address turns out different, or a real domain comes later,
replace `getdeskmuse.pages.dev` in `website/index.html`, `robots.txt` and `sitemap.xml`.
