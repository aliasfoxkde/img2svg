# img2svg Wiki

This directory holds ready-to-publish pages for the GitHub Wiki. GitHub keeps
Wiki content in a separate `img2svg.wiki.git` repository, so these files are not
published automatically.

To publish or update them:

```sh
git clone https://github.com/aliasfoxkde/img2svg.wiki.git /tmp/img2svg-wiki
cp docs/wiki/*.md /tmp/img2svg-wiki/
cd /tmp/img2svg-wiki && git add . && git commit -m "Update wiki" && git push
```

Page names map to files: `Home.md` is the landing page, and
`[Getting started](Getting-Started)` links to `Getting-Started.md`.
