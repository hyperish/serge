+++
title = "Pages in Markdown"
description = "How a Markdown file becomes a page of the site, and what the build checks before it does."
status = "alpha"
updated = "2026-12-25"
+++

This page is `content/docs/markdown.md`. The build turns it into HTML, so a
reader gets it **without JavaScript**.

![A file, install.md, goes through build.rs and becomes the address /docs/install](img/build.svg)

## The front matter

A page starts with its title and description, in [TOML](https://toml.io/):

```toml
+++
title = "Install"
description = "Install the hyve command and open a first project." # 50 to 160 characters
status = "preview"
+++
```

| Key | Needed | What it says |
|:----|:------:|:-------------|
| `title` | yes | The page's name, in the tab and in search results |
| `description` | yes | One sentence for search results |
| `status` | no | `alpha`, `preview` or `stable` |

## What the build checks

> A wrong page does not reach a reader.

- The front matter, with the line of what is wrong
- Links to other pages, such as [the Linux part of the install guide](install.md#linux)
- Images, which get a hash and their size

## Drawing a page

A route draws a page with `Prose`:

```rust
/// One document.
#[component]
fn Doc(page: &'static Page) -> Element {
    ui! {
        Heading { level: 1, "{page.title}" }
        Prose { doc: page.body }
    }
}
```

The same page in a script of the browser would be:

```ts
export async function page(path: string): Promise<string> {
  const response = await fetch(`/docs/${path}`); // the same HTML
  return response.text();
}
```
