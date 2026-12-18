import { describe, expect, it } from "vitest";
import type { PopoverDOM } from "driver.js";
import {
  enhanceDriverPopover,
  PRODUCT_TOUR_SELECTORS,
  PRODUCT_TOUR_STEP_COUNT,
} from "@/lib/product-tour";

class FakeEl {
  className = "";
  textContent = "";
  parentElement: FakeEl | null = null;
  children: FakeEl[] = [];
  private css = new Map<string, string>();
  style = {
    width: "",
    setProperty: (key: string, value: string) => {
      this.css.set(key, value);
    },
    getPropertyValue: (key: string) => this.css.get(key) ?? "",
  };

  constructor(public tagName = "div") {}

  append(...nodes: FakeEl[]) {
    for (const node of nodes) {
      node.parentElement = this;
      this.children.push(node);
    }
  }

  replaceChildren(...nodes: FakeEl[]) {
    for (const child of this.children) child.parentElement = null;
    this.children = [];
    this.append(...nodes);
  }

  insertBefore(node: FakeEl, reference: FakeEl | null) {
    node.parentElement = this;
    const index = reference ? this.children.indexOf(reference) : -1;
    if (index === -1) this.children.push(node);
    else this.children.splice(index, 0, node);
    return node;
  }

  querySelector(selector: string): FakeEl | null {
    const want = selector.startsWith(".") ? selector.slice(1) : selector;
    const walk = (el: FakeEl): FakeEl | null => {
      if (el.className.split(/\s+/).includes(want)) return el;
      for (const child of el.children) {
        const found = walk(child);
        if (found) return found;
      }
      return null;
    };
    return walk(this);
  }

  set innerHTML(html: string) {
    this.children = [];
    if (html.includes("pulse-driver-kicker")) {
      const kicker = new FakeEl("p");
      kicker.className = "pulse-driver-kicker";
      const step = new FakeEl("span");
      step.className = "pulse-driver-step";
      this.append(kicker, step);
    }
    if (html.includes("pulse-driver-track__fill")) {
      const fill = new FakeEl("span");
      fill.className = "pulse-driver-track__fill";
      this.append(fill);
    }
  }
}

function mockPopover(): PopoverDOM {
  const wrapper = new FakeEl("div");
  wrapper.className = "driver-popover pulse-driver-popover";
  const arrow = new FakeEl("div");
  const title = new FakeEl("div");
  title.className = "driver-popover-title";
  title.textContent = "Title";
  const description = new FakeEl("div");
  description.className = "driver-popover-description";
  description.textContent = "Description";
  const footer = new FakeEl("div");
  footer.className = "driver-popover-footer";
  wrapper.append(arrow, title, description, footer);

  return {
    wrapper: wrapper as unknown as HTMLElement,
    arrow: arrow as unknown as HTMLElement,
    title: title as unknown as HTMLElement,
    description: description as unknown as HTMLElement,
    footer: footer as unknown as HTMLElement,
    progress: new FakeEl("span") as unknown as HTMLElement,
    previousButton: new FakeEl("button") as unknown as HTMLButtonElement,
    nextButton: new FakeEl("button") as unknown as HTMLButtonElement,
    closeButton: new FakeEl("button") as unknown as HTMLButtonElement,
    footerButtons: new FakeEl("div") as unknown as HTMLElement,
  };
}

describe("product tour", () => {
  it("covers first-run setup, Git, and the locked mock", () => {
    expect(PRODUCT_TOUR_STEP_COUNT).toBeGreaterThanOrEqual(PRODUCT_TOUR_SELECTORS.length);
    expect(PRODUCT_TOUR_SELECTORS).toEqual(
      expect.arrayContaining([
        "[data-tour='onboarding']",
        "[data-tour='git-workspace']",
        "[data-tour='mock-server']",
      ]),
    );
  });

  it("enhances the Driver popover with field-manual chrome", () => {
    const previousDocument = (globalThis as { document?: unknown }).document;
    (globalThis as { document: { createElement: (tag: string) => FakeEl } }).document = {
      createElement: (tag: string) => new FakeEl(tag),
    };
    const popover = mockPopover();
    const wrapper = popover.wrapper as unknown as FakeEl;

    enhanceDriverPopover(popover, { index: 2, total: 9, locale: "en" });
    expect(wrapper.querySelector(".pulse-driver-kicker")?.textContent).toBe("Tour");
    expect(wrapper.querySelector(".pulse-driver-step")?.textContent).toBe("03 / 09");
    expect(wrapper.querySelector(".pulse-driver-track__fill")).toBeTruthy();
    expect(wrapper.style.getPropertyValue("--pulse-tour-progress")).toBe("33%");
    expect((popover.title as unknown as FakeEl).parentElement?.className).toBe("pulse-driver-body");

    enhanceDriverPopover(popover, { index: 8, total: 9, locale: "sk" });
    expect(wrapper.querySelector(".pulse-driver-kicker")?.textContent).toBe("Prehliadka");
    expect(wrapper.querySelector(".pulse-driver-step")?.textContent).toBe("09 / 09");
    expect(wrapper.style.getPropertyValue("--pulse-tour-progress")).toBe("100%");

    if (previousDocument === undefined) {
      delete (globalThis as { document?: unknown }).document;
    } else {
      (globalThis as { document: unknown }).document = previousDocument;
    }
  });
});
