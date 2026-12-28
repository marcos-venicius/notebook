// The menu of blocks, under the `/` that opened it (FR-13, FR-14). The caret
// stays in the note. What it offers and inserts is in ../lib/blocks.js.

import { CLOSE, insertBlock, offered, slash } from "../lib/blocks.js";
import { besideLine } from "../lib/menu.js";
import { EditorView, keymap, Prec } from "../vendor/codemirror.js";

/**
 * @param {(key: string) => string} t
 * @param {Record<string, string[]>} names each block's names, in every language
 * @param {() => void} pickImage asks for the image to put there
 */
export function blockMenu(t, names, pickImage) {
  const element = document.getElementById("blocks");
  let blocks = [];
  let at = 0;
  /** The view that showed them, since a note may have several (columns.js). */
  let owner = null;

  const select = (index) => {
    at = index;
    for (const [n, item] of [...element.children].entries()) {
      item.ariaSelected = String(n === at);
    }
    element.children[at].scrollIntoView({ block: "nearest" });
  };

  const insert = (view, index) => {
    const { name } = blocks[index];
    view.dispatch(insertBlock(view.state, name), { scrollIntoView: true });
    view.focus();
    if (name === "image") {
      pickImage();
    }
  };

  const itemOf = (view, { name, keys }, index) => {
    const item = document.createElement("div");
    item.className = "menu-item";
    item.role = "option";
    const title = document.createElement("span");
    title.textContent = t(`blocks.${name}`);
    const hint = document.createElement("span");
    hint.className = "markdown";
    hint.textContent = keys;
    item.append(title, hint);
    item.addEventListener("pointermove", () => index !== at && select(index));
    item.addEventListener("mousedown", (event) => {
      // The note keeps the focus.
      event.preventDefault();
      if (event.button === 0) {
        insert(view, index);
      }
    });
    return item;
  };

  const place = {
    read(view) {
      return element.hidden ? null : view.coordsAtPos(view.state.field(slash));
    },
    write(line) {
      if (line) {
        element.style.left = `${line.left}px`;
        element.style.top = `${besideLine(line, element.offsetHeight, window.innerHeight)}px`;
      }
    },
  };

  const draw = (view) => {
    if (!view.hasFocus && view !== owner) {
      return;
    }
    owner = view;
    const next = view.hasFocus ? offered(view.state, names) : [];
    if (next.map(({ name }) => name).join() !== blocks.map(({ name }) => name).join()) {
      blocks = next;
      element.replaceChildren(...blocks.map((block, index) => itemOf(view, block, index)));
      element.hidden = blocks.length === 0;
      if (blocks.length > 0) {
        select(0);
      }
    }
    if (blocks.length > 0) {
      view.requestMeasure(place);
    }
  };

  const key = (run) => (view) => {
    if (blocks.length === 0) {
      return false;
    }
    run(view);
    return true;
  };

  return [
    slash,
    Prec.highest(
      keymap.of([
        { key: "ArrowDown", run: key(() => select((at + 1) % blocks.length)) },
        { key: "ArrowUp", run: key(() => select((at || blocks.length) - 1)) },
        { key: "Enter", run: key((view) => insert(view, at)) },
        { key: "Escape", run: key((view) => view.dispatch({ userEvent: CLOSE })) },
      ]),
    ),
    EditorView.updateListener.of(({ view }) => draw(view)),
    EditorView.domEventHandlers({ scroll: (_, view) => draw(view) }),
  ];
}
