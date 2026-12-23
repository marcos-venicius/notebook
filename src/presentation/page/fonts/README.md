# Bundled fonts

Compiled into the `notebook` binary and served over `notebook://`, so the app looks the same
on a machine that has none of them installed (FR-40). Latin and Latin Extended subsets only,
variable. Inter and JetBrains Mono are the same files as in `csview` and `mark`; Literata comes
from the npm package `@fontsource-variable/literata` 5.3.1 (its `standard` files, which have the
weight and the optical size).

| Font           | Used for             | Upstream                                     | License                                            |
| -------------- | -------------------- | -------------------------------------------- | -------------------------------------------------- |
| Literata       | The text of the note | <https://github.com/googlefonts/literata>    | SIL Open Font License 1.1, `Literata-OFL.txt`      |
| Inter          | The interface        | <https://github.com/rsms/inter>              | SIL Open Font License 1.1, `Inter-OFL.txt`         |
| JetBrains Mono | Shortcuts            | <https://github.com/JetBrains/JetBrainsMono> | SIL Open Font License 1.1, `JetBrainsMono-OFL.txt` |

`../style.css` declares the `@font-face` rules with relative URLs, which resolve against
the stylesheet's own address.
