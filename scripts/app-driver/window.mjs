// Acting in Mini-Me Canary's window as a user would: elements are found by the text a user
// sees or hears (visible text, accessible name, label), never by test IDs.

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { openSession } from "./session.mjs";

const SCREENSHOTS = fileURLToPath(new URL("../../.tools/app-driver/screenshots/", import.meta.url));
const MARK = "data-app-driver-target";

/**
 * Runs in the page: marks the one visible element `kind` ("click" or "field") names `text`, and
 * returns how many matched. Clickables match on aria-label, title or their whole visible text;
 * fields on their label, aria-label or placeholder.
 */
function markInPage(text, kind, mark) {
  const visible = (el) => el.getClientRects().length > 0;
  const own = (s) => (s ?? "").replace(/\s+/g, " ").trim();
  const clickables =
    'button, a, [role="button"], [role="tab"], [role="link"], [role="menuitem"], ' +
    '[role="option"], [role="switch"], [role="checkbox"], [role="radio"], summary';
  const fields = 'input:not([type="hidden"]), textarea, select, [contenteditable="true"]';
  document.querySelectorAll(`[${mark}]`).forEach((el) => el.removeAttribute(mark));
  const found = [...document.querySelectorAll(kind === "click" ? clickables : fields)]
    .filter(visible)
    .filter((el) =>
      kind === "click"
        ? [el.getAttribute("aria-label"), el.getAttribute("title"), el.innerText].some(
            (s) => own(s) === text,
          )
        : [
            el.getAttribute("aria-label"),
            el.getAttribute("placeholder"),
            ...[...(el.labels ?? [])].map((l) => l.innerText),
          ].some((s) => own(s) === text),
    );
  if (found.length === 1) found[0].setAttribute(mark, "");
  return found.length;
}

async function find(browser, text, kind) {
  const count = await browser.execute(markInPage, text, kind, MARK);
  const what = kind === "click" ? "clickable element" : "field";
  if (count === 0) throw new Error(`No visible ${what} shows or is named "${text}".`);
  if (count > 1) throw new Error(`${count} visible ${what}s match "${text}"; nothing was done.`);
  return browser.$(`[${MARK}]`);
}

export async function click(browser, text) {
  const element = await find(browser, text, "click");
  await element.click();
}

export async function readText(browser) {
  return browser.execute(() => document.body.innerText);
}

export async function screenshot(browser) {
  mkdirSync(SCREENSHOTS, { recursive: true });
  const path = join(SCREENSHOTS, `${new Date().toISOString().replace(/[:.]/g, "-")}.png`);
  await browser.saveScreenshot(path);
  return path;
}

export const windowCommands = {
  click: {
    usage: "click <text>",
    summary: "Click the element with this visible text or accessible name",
    run: async ([text]) => {
      if (!text) throw new Error("Give the text to click, such as: click Settings");
      await click(await openSession(), text);
      console.log(`Clicked "${text}".`);
    },
  },
  type: {
    usage: "type <label> <text>",
    summary: "Replace the text of the field with this label",
    run: async ([label, text]) => {
      if (!label || text === undefined)
        throw new Error('Give a label and the text, such as: type "Model ID" claude-haiku-5-5');
      const browser = await openSession();
      const field = await find(browser, label, "field");
      await field.setValue(text);
      console.log(`Typed into "${label}".`);
    },
  },
  read: {
    summary: "Print the window's visible text",
    run: async () => console.log(await readText(await openSession())),
  },
  screenshot: {
    summary: "Save a PNG of the window and print its path",
    run: async () => console.log(await screenshot(await openSession())),
  },
};
