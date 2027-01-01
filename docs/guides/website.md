# The website

`website/` is the page at `deskmuse.pages.dev`: plain HTML, CSS and JavaScript. There is nothing to build or install.

- Look at it: `python -m http.server 5301 --directory website`, then open `http://localhost:5301`.
- The download button asks GitHub for the newest release with a `-setup.exe`. Until there is one it links to GitHub.
- Her answers and the lines of her personalities are copied from the app. Change them here when they change there.
- Her pictures are drawn by the app itself (`?demo=perch`, `behindRight`, `react-talk` and so on, see `host.ts`).
- `_headers` sets the security rules. They allow no inline scripts or styles and no other site than `api.github.com`.

## Putting it online (once)

Cloudflare Pages, free, without a card:

1. Sign up at `dash.cloudflare.com`, then **Workers & Pages → Create application → Pages → Connect to Git**.
2. Choose GitHub and allow only this repository.
3. Project name: `deskmuse`. That becomes the address, `deskmuse.pages.dev`.
4. Production branch: `main`. Framework: none. Build command: empty. Build output directory: `website`.
5. **Save and Deploy**.

From then on every push to `main` updates the site. If the address turns out different, or a real domain comes later,
replace `deskmuse.pages.dev` in `website/index.html`, `robots.txt` and `sitemap.xml`.
