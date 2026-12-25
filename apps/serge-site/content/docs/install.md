+++
title = "Install"
description = "Install the hyve command, make a first project and open it in the browser."
status = "preview"
updated = "2026-12-25"
redirect_from = ["/install"]
+++

Only in the static install guide: this page has no program to load.

## Get the command

1. Install the command.

   ```sh
   cargo install hyve
   ```

2. Make a project and open it.

   ```sh
   hyve new shop
   cd shop
   hyve dev
   ```

## On Linux {#linux}

A window needs `libxkbcommon`; the web needs nothing more.

Next: [how routes work](/docs/routing), or [how this page is written](markdown.md).
