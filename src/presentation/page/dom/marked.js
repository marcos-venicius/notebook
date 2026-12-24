// A name with the letters a search found marked (FR-25, FR-54).

/**
 * @param {HTMLElement} element
 * @param {string} name
 * @param {{ from: number, to: number } | null} match
 */
export function writeName(element, name, match) {
  if (!match || match.from === match.to) {
    element.textContent = name;
    return;
  }
  const found = document.createElement("b");
  found.textContent = name.slice(match.from, match.to);
  element.replaceChildren(name.slice(0, match.from), found, name.slice(match.to));
}
