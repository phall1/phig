# phig.phall.io

A static page written by a Blood program, with phig running inside it as
WebAssembly.

- `src/capture.blood` records what Git says about one repository into
  `dist/data`. `src/record.blood` names each answer.
- `src/screen.blood` runs phig's app and view on those answers, using phig's own
  parsers (`src/decode.blood`), and `src/html.blood` turns the cells into HTML.
- `src/page.blood` and `src/style.blood` write the page. Its first screen and
  its key table come from phig itself.
- `src/demo.blood` exports the functions the browser calls, and `static/host.js`
  is the JavaScript that loads the module and passes keys, clicks, and fetched
  records to it.

```sh
site/build.sh              # record a fresh clone of this repository
site/build.sh ~/some/repo  # record another one
```

`dist/demo.svg` is the picture in the main README; copy it to
`assets/phig-demo.svg` when the screens change.

Serve `site/dist` with any static file server to look at it. `npx wrangler
deploy` in this directory publishes it to Cloudflare.

The page's font is a subset of JetBrains Mono, under the license in
`static/fonts/OFL.txt`.
