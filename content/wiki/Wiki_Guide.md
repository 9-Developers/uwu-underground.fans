+++
title = "Wiki Guide"
summary = "How pages on the UwU Underground Wiki are written."
categories = ["Help"]
+++

Every page is a Markdown file in `content/wiki/`. The file name is the page's
address: `Fan_Art.md` is served at `/wiki/Fan_Art`.

## Front matter

Each file starts with TOML between `+++` lines:

```toml
+++
title = "Fan Art"
summary = "One sentence shown in search results and category lists."
categories = ["Creative works"]

[infobox]
image = "images/fan-art.webp"
image_alt = "Describe the image"
caption = "Optional caption"
rows = [
  { label = "Started", value = "2026" },
]
+++
```

Only `title` is required. The infobox and its image are optional; an image
needs `image_alt`.

## Linking

- `[[Fan Art]]` links to another page.
- `[[Fan Art|our gallery]]` changes the link text.
- `[[Fan Art#History]]` links to a section.
- `[[Category:Creative works]]` links to a category listing.

Links to pages that do not exist yet are shown in red.

## Sections and images

Use `##` and `###` headings; pages with two or more get a table of contents.
Store images in `public/images/` and embed them with
`![Description](images/file.webp)`. Raw HTML is shown as plain text.
