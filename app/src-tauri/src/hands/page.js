// Finds things on the page by what a person would call them. An expression:
// the same object each time, until the page loads again.
(() => {
  const KEPT = "__zootrHands";
  if (window[KEPT]) return window[KEPT];

  const USED =
    "a[href], button, input:not([type=hidden]), select, textarea, summary, [contenteditable=''], [contenteditable=true], [tabindex]:not([tabindex='-1'])";
  const LISTED = `${USED}, [role], h1, h2, h3, h4, img[alt]`;
  const ROLES = {
    A: "link",
    BUTTON: "button",
    IMG: "img",
    SELECT: "dropdown",
    SUMMARY: "button",
    TEXTAREA: "field",
    H1: "heading",
    H2: "heading",
    H3: "heading",
    H4: "heading",
  };
  const INPUTS = {
    button: "button",
    checkbox: "checkbox",
    color: "color",
    file: "file",
    radio: "radio",
    range: "slider",
    reset: "button",
    submit: "button",
  };
  const SILENT = ["none", "presentation"];
  const LONGEST = 80;
  const WAIT_MS = 10_000;

  let marks = [];

  const squish = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const texts = (all) => squish([...all].map((e) => e.innerText).join(" "));

  const role = (e) =>
    e.getAttribute("role") ??
    (e.tagName === "INPUT"
      ? (INPUTS[e.type] ?? "field")
      : (ROLES[e.tagName] ?? "item"));

  const name = (e) => {
    const ids = e.getAttribute("aria-labelledby")?.split(/\s+/) ?? [];
    const by = ids.map((id) => document.getElementById(id)).filter(Boolean);
    const field = e.matches("input, select, textarea");
    return (
      texts(by) ||
      squish(e.getAttribute("aria-label")) ||
      texts(e.labels ?? []) ||
      squish(e.alt) ||
      squish(field ? e.placeholder : e.innerText) ||
      squish(e.title) ||
      squish(e.querySelector("svg title")?.textContent)
    );
  };

  const state = (e) => {
    const is = (word) => e.getAttribute(`aria-${word}`);
    const { top, left, bottom, right } = e.getBoundingClientRect();
    const states = {
      disabled: off(e),
      checked: e.checked || is("checked") === "true",
      pressed: is("pressed") === "true",
      selected: is("selected") === "true",
      expanded: is("expanded") === "true",
      collapsed: is("expanded") === "false",
      current: is("current") && is("current") !== "false",
      focused: e === document.activeElement,
      "off screen":
        bottom <= 0 || right <= 0 || top >= innerHeight || left >= innerWidth,
    };
    const words = Object.keys(states).filter((word) => states[word]);
    const closed = role(e) === "combobox" ? squish(e.innerText) : null;
    const chosen = e.selectedOptions?.[0]?.label ?? closed;
    const value = e.matches("input, textarea") ? e.value : chosen;
    const shown = value ?? is("valuetext") ?? is("valuenow");
    const plain = !["checkbox", "radio"].includes(e.type);
    if (shown && plain) words.push(`is ${JSON.stringify(shown)}`);
    return words.join(", ");
  };

  const off = (e) => e.matches(":disabled, [aria-disabled=true]");

  const seen = (e) =>
    e.isConnected &&
    !e.closest("[aria-hidden=true], [inert]") &&
    e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
    e.getClientRects().length > 0;

  const listed = () =>
    [...document.querySelectorAll(LISTED)].filter(
      (e) =>
        seen(e) && !SILENT.includes(role(e)) && (e.matches(USED) || name(e)),
    );

  const see = () => {
    marks = listed();
    return marks.map((e, i) => ({
      at: `@${i}`,
      role: role(e),
      name: name(e).slice(0, LONGEST),
      state: state(e),
    }));
  };

  // One that `see` didn't list gets a mark too. The others keep theirs.
  const told = (e) => {
    if (!marks.includes(e)) marks.push(e);
    const said = JSON.stringify(name(e).slice(0, LONGEST));
    return `@${marks.indexOf(e)} ${role(e)} ${said}`;
  };

  // The innermost of `all`, and only what can be used when any can.
  const narrowed = (all) => {
    const used = all.filter((e) => e.matches(`${USED}, [role]`));
    const kept = used.length ? used : all;
    return kept.filter((e) => !kept.some((o) => o !== e && e.contains(o)));
  };

  // The one thing `target` names, of those `only` matches.
  const find = (target, only = "*") => {
    if (/^@\d+$/.test(target)) {
      const e = marks[Number(target.slice(1))];
      if (!e) throw new Error(`there is no ${target}: \`see\` the page first`);
      if (!seen(e)) throw new Error(`${target} is gone: \`see\` the page again`);
      return e;
    }
    const all = listed().filter((e) => e.matches(only));
    const want = squish(target);
    const low = want.toLowerCase();
    const tries = [
      () => all.filter((e) => name(e) === want),
      () => all.filter((e) => name(e).toLowerCase().includes(low)),
      () =>
        [...document.body.querySelectorAll("*")].filter(
          (e) =>
            !e.childElementCount &&
            squish(e.textContent) === want &&
            e.matches(only) &&
            seen(e),
        ),
    ];
    for (const look of tries) {
      const found = narrowed(look());
      if (found.length === 1) return found[0];
      if (found.length)
        throw new Error(
          `${found.length} things are named ${JSON.stringify(want)}: ${found.map(told).join("; ")}`,
        );
    }
    throw new Error(`nothing on the page is named ${JSON.stringify(want)}`);
  };

  // `target` brought into view, and its box there.
  const box = async (target) => {
    const e = find(target);
    // An inline one can run over two lines, with nothing in the middle.
    const at = () => e.getClientRects()[0];
    const { top, left, bottom, right } = at();
    if (top < 0 || left < 0 || bottom > innerHeight || right > innerWidth) {
      e.scrollIntoView({
        behavior: "instant",
        block: "center",
        inline: "center",
      });
      // A list that draws only what shows draws again.
      await new Promise((done) =>
        requestAnimationFrame(() => requestAnimationFrame(done)),
      );
    }
    if (!seen(e)) throw new Error(`${told(e)} went as it scrolled into view`);
    return [e, at()];
  };

  // Where to point at `target`, which nothing may cover.
  const point = async (target, press) => {
    const [e, { x, y, width, height }] = await box(target);
    if (press && off(e)) throw new Error(`${told(e)} is disabled`);
    const at = { x: x + width / 2, y: y + height / 2 };
    const hit = document.elementFromPoint(at.x, at.y);
    const own = [e, ...(e.labels ?? [])].some((o) => o.contains(hit));
    if (!own)
      throw new Error(
        `${told(e)} is covered by ${hit ? told(hit) : "the window's edge"}`,
      );
    return at;
  };

  const rect = async (target) => {
    const { x, y, width, height } = (await box(target))[1];
    return [x, y, width, height];
  };

  // Sets it, or gives back the mark of a dropdown that has to be opened.
  const pick = (target, value) => {
    const KINDS = "select, input[type=color], [role=combobox]";
    const e = find(target, KINDS);
    if (!e.matches(KINDS))
      throw new Error(`${told(e)} isn't a dropdown or a color`);
    if (role(e) === "combobox") return told(e).split(" ")[0];
    if (off(e)) throw new Error(`${told(e)} is disabled`);
    let next = value.toLowerCase();
    if (e.tagName === "SELECT") {
      const all = [...e.options].filter((o) => !o.disabled);
      const chosen =
        all.find((o) => squish(o.label) === squish(value)) ??
        all.find((o) => o.value === value);
      if (!chosen)
        throw new Error(
          `${told(e)} has no ${JSON.stringify(value)}, only ${all.map((o) => squish(o.label)).join(", ")}`,
        );
      next = chosen.value;
    } else if (!/^#[0-9a-f]{6}$/.test(next)) {
      throw new Error("a color is `#rrggbb`");
    }
    // The element's own setter: React watches the one on the instance.
    Object.getOwnPropertyDescriptor(
      Object.getPrototypeOf(e),
      "value",
    ).set.call(e, next);
    for (const kind of ["input", "change"])
      e.dispatchEvent(new Event(kind, { bubbles: true }));
    return null;
  };

  // Where the open dropdown's `value` is.
  const option = (value) => {
    const all = [...document.querySelectorAll("[role=option]")].filter(seen);
    const e = all.find((o) => name(o) === squish(value));
    if (e) return point(told(e).split(" ")[0], true);
    const only = all.map(name).join(", ") || "nothing";
    throw new Error(`no ${JSON.stringify(value)} to pick, only ${only}`);
  };

  const wait = async (text) => {
    const want = squish(text);
    const until = performance.now() + WAIT_MS;
    const there = () =>
      squish(document.body.innerText).includes(want) ||
      listed().some((e) => name(e).includes(want));
    while (!there()) {
      if (performance.now() > until)
        throw new Error(
          `${JSON.stringify(want)} didn't show in ${WAIT_MS / 1000} s`,
        );
      await new Promise((done) => setTimeout(done, 100));
    }
    return null;
  };

  window[KEPT] = { see, point, rect, pick, option, wait };
  return window[KEPT];
})()
