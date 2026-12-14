// Fixed sequences of window commands, for checks that are run often.

import { openSession } from "./session.mjs";
import { click, screenshot } from "./window.mjs";

// The longest a model test can take: a Custom provider's six minutes, plus a margin.
const TEST_MODEL_WAIT_MS = 6.5 * 60 * 1000;

async function testModel() {
  const browser = await openSession();
  // Clicking Settings while it is open closes it, so open it only when its pages are not shown.
  try {
    await click(browser, "Models & keys");
  } catch {
    await click(browser, "Settings");
    await click(browser, "Models & keys");
  }
  await click(browser, "Test model");
  const popover = () =>
    browser.execute(
      () => document.querySelector('[data-slot="popover-content"]')?.innerText.trim() ?? "",
    );
  const ended = async () => {
    const text = await popover();
    return text !== "" && !text.startsWith("Testing the model");
  };
  await browser.waitUntil(ended, {
    timeout: TEST_MODEL_WAIT_MS,
    interval: 1000,
    timeoutMsg: "The model test did not end in time.",
  });
  console.log(await popover());
  console.log(await screenshot(browser));
}

const flows = { "test-model": testModel };

export const flowCommand = {
  flow: {
    usage: "flow <name>",
    summary: `Run a fixed check: ${Object.keys(flows).join(", ")}`,
    run: async ([name]) => {
      const flow = flows[name];
      if (!flow)
        throw new Error(`Unknown flow "${name ?? ""}". Flows: ${Object.keys(flows).join(", ")}`);
      await flow();
    },
  },
};
