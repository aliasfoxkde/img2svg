# img2svg Wiki

This directory holds ready-to-publish pages for the GitHub Wiki. GitHub keeps
Wiki content in a separate `img2svg.wiki.git` repository, so these files are not
published automatically.

To publish or update them:

```sh
git clone https://github.com/aliasfoxkde/img2svg.wiki.git /tmp/img2svg-wiki
rm -f /tmp/img2svg-wiki/README.md          # this file is local publishing notes
cp docs/wiki/*.md /tmp/img2svg-wiki/
cd /tmp/img2svg-wiki && git add -A && git commit -m "Update wiki" && git push
```

Page names map to files: `Home.md` is the landing page and `Getting-Started.md`
is the getting-started page. Pages link to each other with absolute Wiki URLs so
the same Markdown also resolves when read from the repository.
