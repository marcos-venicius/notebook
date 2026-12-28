// The images of a note (FR-83): what each one is and where it is asked for.
// Which file it is, Rust says (domain/images.rs).

import { StateEffect, StateField } from "../vendor/codemirror.js";
import { nodesIn } from "./note.js";
import { tableAt } from "./table.js";

/** What the address of an image of the folder of images starts with. */
const SCHEME = "notebook://";

/** Says that the note is in another folder. */
export const setFolder = StateEffect.define();

/** Whether an address is of the internet. */
const isWeb = (address) => /^https?:\/\//i.test(address);

/**
 * The folder a note is in, as Rust tells it, which the addresses of its images
 * are read from. While it is null, as in a private note that is hidden, no
 * image is asked for. Where there is no such field, as in a table's cell, an
 * image is only text.
 */
export const noteFolder = StateField.define({
  create: () => null,
  update: (folder, { effects }) =>
    effects.reduce((now, effect) => (effect.is(setFolder) ? effect.value : now), folder),
});

/**
 * The text and the address of the image at `node`, or null when its address
 * is somewhere else in the note.
 */
export function imageIn(state, node) {
  const url = node.getChild("URL");
  if (!url) {
    return null;
  }
  const [open, close] = node.getChildren("LinkMark");
  const address = state.sliceDoc(url.from, url.to).replace(/^<(.*)>/, "$1");
  return { text: state.sliceDoc(open.to, close.from), address };
}

/**
 * Where the image at `address` comes from, in a note in `folder`: the internet,
 * or this computer, through Rust. Null when it is not to be asked for.
 */
export function sourceOf(folder, address) {
  if (folder === null) {
    return null;
  }
  if (isWeb(address)) {
    return address;
  }
  const scheme = address.match(/^([a-z][a-z0-9+.-]*):/i)?.[1].toLowerCase();
  if (address === "" || (scheme && scheme !== "notebook" && scheme !== "file")) {
    return null;
  }
  return `/image?folder=${encodeURIComponent(folder)}&address=${encodeURIComponent(address)}`;
}

/**
 * Whether an image can be brought into the folder of images (FR-87): one from
 * elsewhere in this computer, once it `shows`, or one of the internet, to have
 * it offline too.
 */
export const canBring = (address, shows) => (shows ? !address.startsWith(SCHEME) : isWeb(address));

/**
 * Whether Rust is to be asked for what was copied (FR-86): files, which
 * WebKitGTK names with nothing in them, or what has no text, as an image.
 * @param {{ types: Iterable<string>, getData: (type: string) => string }} copied
 */
export function isForRust(copied) {
  const files = "text/uri-list";
  return (
    copied.getData("text/plain") === "" ||
    ([...copied.types].includes(files) && copied.getData(files) === "")
  );
}

/** The Markdown of images of the folder of images, by their names. */
export const markdownOf = (names) => names.map((name) => `![](${SCHEME}${name})`).join(" ");

/**
 * Where what is dropped at `at` goes: `pos`, and the `table` it goes under
 * rather than in the middle of, or null.
 */
export function dropPlace(state, at) {
  const pos = Math.min(at, state.doc.length);
  const table = tableAt(state, pos);
  return { pos: table?.to ?? pos, table };
}

/**
 * The change that puts images in a note, where the caret is or, when they
 * were dropped at `at`, where {@link dropPlace} says.
 */
export function insertImages(state, names, at) {
  const insert = markdownOf(names);
  let { from, to } = state.selection.main;
  if (at !== null) {
    from = dropPlace(state, at).pos;
    to = from;
  }
  return {
    changes: { from, to, insert },
    selection: { anchor: from + insert.length },
    userEvent: "input.paste",
  };
}

/**
 * The change that gives the image at `at` its place in the folder of images;
 * null when the note no longer has it there with that `address`.
 */
export function replaceAddress(state, at, address, name) {
  const end = Math.min(at, state.doc.length);
  const image = nodesIn(state, "Image", end, end).find(
    (node) => imageIn(state, node)?.address === address,
  );
  if (!image) {
    return null;
  }
  const { from, to } = image.getChild("URL");
  return { changes: { from, to, insert: SCHEME + name }, userEvent: "input" };
}
