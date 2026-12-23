// The playground page: editor, typing help, on-screen keyboard and output.
import { EXAMPLES } from "./examples.js";
import { explain, highlight, whereIs } from "./language.js";
import { FILE } from "./runner.js";
import { inGurmukhi, phraseBefore, suggest } from "./typing.js";
import { WORDS } from "./words.js";

const $ = (id) => document.getElementById(id);
const [code, paint, list, output] = ["code", "paint", "suggestions", "output"].map($);

function element(tag, props = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

function toast(text) {
  $("toast").textContent = text;
  $("toast").classList.add("on");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => $("toast").classList.remove("on"), 2600);
}

// Storage can be unavailable (private windows); the page works without it.
const saved = {
  get: (key) => { try { return localStorage.getItem(key); } catch { return null; } },
  set: (key, value) => { try { localStorage.setItem(key, value); } catch { /* not saved */ } },
};

// -------------------------------------------------------------------- editor

/** The word being typed in English letters: { start, end, options, chosen }. */
let pending = null;
/** A word the user chose to keep in English letters: { start, word }. */
let kept = null;
/** Set while the page itself edits the text. */
let editing = false;

/** Replaces part of the text and leaves the caret after it. Can be undone. */
function replace(start, end, text) {
  editing = true;
  code.focus();
  code.setSelectionRange(start, end);
  // execCommand is the only way to edit a textarea and keep its undo history.
  const done = text === "" ? start === end || document.execCommand("delete") : document.execCommand("insertText", false, text);
  if (!done) code.setRangeText(text, start, end, "end");
  editing = false;
}

/** Redraws the coloured text behind the (transparent) textarea. */
function draw() {
  const lines = [element("div")];
  let at = 0;
  const add = (cls, text) => {
    if (text) lines.at(-1).append(cls ? element("span", { className: cls }, text) : text);
  };
  for (const [cls, piece] of highlight(code.value)) {
    piece.split("\n").forEach((text, i) => {
      if (i > 0) {
        lines.push(element("div"));
        at += 1;
      }
      if (pending && at < pending.end && at + text.length > pending.start) {
        const [a, b] = [Math.max(0, pending.start - at), pending.end - at];
        add(cls, text.slice(0, a));
        add("pending", text.slice(a, b));
        add(cls, text.slice(b));
      } else add(cls, text);
      at += text.length;
    });
  }
  paint.replaceChildren(...lines);
}

/** Where a text position is on screen. */
function rectAt(position) {
  const before = code.value.slice(0, position).split("\n");
  const line = paint.children[before.length - 1];
  let left = before.at(-1).length;
  const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    if (left <= node.length) {
      const range = document.createRange();
      range.setStart(node, left);
      range.setEnd(node, left);
      const rect = range.getClientRects()[0];
      if (rect) return rect;
    }
    left -= node.length;
  }
  return line.getBoundingClientRect();
}

function keepCaretVisible() {
  const [rect, box] = [rectAt(code.selectionEnd), $("editor").getBoundingClientRect()];
  const below = rect.top + 45 - box.bottom;
  const above = box.top + 15 - rect.top;
  if (below > 0) $("editor").scrollTop += below;
  else if (above > 0) $("editor").scrollTop -= above;
}

// --------------------------------------------------------------- typing help

/** The English-letter word that ends at `end`, if any. */
function wordAt(end) {
  const before = code.value.slice(0, end);
  let [word] = /[A-Za-z_][A-Za-z0-9_]*$/.exec(before) ?? [""];
  let start = end - word.length;
  const slashes = /\\*$/.exec(before.slice(0, start))[0].length;
  const where = whereIs(before.slice(0, start));
  if (where === "text" && slashes % 2 === 1) {
    // The first letter belongs to an escape such as \n.
    word = word.slice(1);
    start += 1;
  }
  if (!/[A-Za-z]/.test(word) || /[0-9੦-੯]$/.test(code.value.slice(0, start))) return null;
  // Right after Gurmukhi letters it continues a name, not a Sapp word.
  const joined = /[\p{L}\p{M}_]$/u.test(code.value.slice(0, start));
  return { word, start, end, where: joined ? "text" : where };
}

function showSuggestions() {
  list.hidden = !pending;
  code.removeAttribute("aria-activedescendant");
  if (!pending) return;
  list.replaceChildren(
    ...pending.options.map((o, i) => {
      const item = element("li", { id: `option-${i}`, role: "option" }, element("span", {}, o.text));
      item.setAttribute("aria-selected", String(i === pending.chosen));
      const note = o.english || (o.asTyped ? "as typed" : "");
      if (note) item.append(element("small", {}, note));
      // Keep the focus (and the phone's keyboard) in the editor.
      item.addEventListener("pointerdown", (e) => e.preventDefault());
      item.addEventListener("click", () => accept(i));
      return item;
    }),
  );
  code.setAttribute("aria-activedescendant", `option-${pending.chosen}`);
  const [word, box] = [rectAt(pending.start), list.parentElement.getBoundingClientRect()];
  const screen = window.visualViewport;
  const bottom = screen ? screen.offsetTop + screen.height : innerHeight;
  const fits = word.bottom + list.offsetHeight + 12 < bottom || word.top < list.offsetHeight + 12;
  list.style.left = `${Math.max(0, Math.min(word.left - box.left - 10, box.width - list.offsetWidth))}px`;
  list.style.top = `${(fits ? word.bottom + 6 : word.top - list.offsetHeight - 6) - box.top}px`;
}

function setPending(next) {
  pending = next;
  draw();
  showSuggestions();
}

/** Looks at the word before the caret and offers spellings for it. */
function lookUp() {
  const at = code.selectionStart;
  const found = $("phonetic").checked && at === code.selectionEnd ? wordAt(at) : null;
  if (!found || (kept && kept.start === found.start && found.word.startsWith(kept.word))) {
    setPending(null);
    return;
  }
  setPending({ ...found, options: suggest(found.word, found.where), chosen: 0 });
}

/** Replaces the pending word with a suggestion. */
function accept(index = pending.chosen) {
  const { start, end, word, where, options } = pending;
  const option = options[index];
  pending = null;
  if (option.text === word) {
    kept = { start, word };
  } else {
    kept = null;
    const phrase = where === "code" && index === 0 && phraseBefore(code.value.slice(0, start), word);
    if (phrase) replace(start - phrase.eat, end, phrase.text);
    else replace(start, end, option.text);
  }
  changed();
}

function changed() {
  saved.set("sapp-code", code.value);
  draw();
  showSuggestions();
  keepCaretVisible();
}

code.addEventListener("input", (event) => {
  if (editing) return;
  const at = code.selectionStart;
  const last = code.value[at - 1] ?? "";
  const typed = event.inputType.startsWith("insert") && !event.inputType.startsWith("insertFrom");
  if (pending && typed && !/[A-Za-z0-9_]/.test(last)) {
    // The word just ended: convert it, then put the caret back where it was.
    const word = wordAt(at - 1);
    if (word && word.start === pending.start) {
      const tail = code.value.length - at;
      accept();
      code.setSelectionRange(code.value.length - tail, code.value.length - tail);
      changed();
      return;
    }
  }
  pending = null;
  if (typed || (event.inputType === "deleteContentBackward" && !list.hidden)) lookUp();
  changed();
});

code.addEventListener("beforeinput", (event) => {
  if (editing || (event.inputType !== "insertLineBreak" && event.inputType !== "insertParagraph")) return;
  if (!event.cancelable) return;
  event.preventDefault();
  newLine();
});

function newLine() {
  if (pending) accept();
  const before = code.value.slice(0, code.selectionStart);
  const line = before.slice(before.lastIndexOf("\n") + 1);
  const indent = /^ */.exec(line)[0] + (line.trimEnd().endsWith(":") ? "    " : "");
  replace(code.selectionStart, code.selectionEnd, `\n${indent}`);
  changed();
}

/** After Escape, Tab leaves the editor instead of indenting. */
let tabLeaves = false;
code.addEventListener("keydown", (event) => {
  if (event.isComposing) return;
  const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
    event.preventDefault();
    if (pending) accept();
    start();
  } else if (event.key === "Escape") {
    tabLeaves = true;
    if (pending) kept = { start: pending.start, word: pending.word };
    setPending(null);
    return;
  } else if (pending && plain && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
    event.preventDefault();
    const n = pending.options.length;
    pending.chosen = (pending.chosen + (event.key === "ArrowDown" ? 1 : n - 1)) % n;
    showSuggestions();
  } else if (event.key === "Tab" && plain && !event.shiftKey && !tabLeaves) {
    event.preventDefault();
    if (pending) accept();
    else {
      replace(code.selectionStart, code.selectionEnd, "    ");
      changed();
    }
  }
  tabLeaves = false;
});

// Moving the caret away ends the word without changing it.
document.addEventListener("selectionchange", () => {
  if (!editing && pending && code.selectionStart !== pending.end) setPending(null);
});
code.addEventListener("blur", () => pending && setPending(null));
// Pressing a button (Run, Format …) finishes the word first, like a space does.
document.addEventListener("pointerdown", (event) => {
  if (pending && event.target.closest(".bar button")) accept();
});
$("editor").addEventListener("scroll", () => pending && showSuggestions());
$("phonetic").addEventListener("change", () => setPending(null));

/** Replaces the whole program; can be undone. */
function load(text) {
  pending = kept = null;
  if (code.value === "") code.value = text;
  else replace(0, code.value.length, text);
  code.setSelectionRange(0, 0);
  $("editor").scrollTop = 0;
  draw();
  showSuggestions();
}

// --------------------------------------------------------- on-screen keyboard

const LETTERS = [
  "ਸ:s ਹ:h ਕ:k ਖ:kh ਗ:g ਘ:gh ਙ: ਚ:ch ਛ:chh ਜ:j ਝ:jh ਞ: ਟ:T ਠ:Th ਡ:D ਢ:Dh ਣ:N ਤ:t ਥ:th ਦ:d ਧ:dh ਨ:n ਪ:p ਫ:ph ਬ:b ਭ:bh ਮ:m ਯ:y ਰ:r ਲ:l ਵ:v ੜ:rh ਸ਼:sh ਖ਼: ਗ਼: ਜ਼:z ਫ਼:f ਲ਼:L",
  "ਾ:aa ਿ:i ੀ:ee ੁ:u ੂ:oo ੇ:e ੈ:ai ੋ:o ੌ:au ੰ:n ਂ:n ੱ:kk ੍: ਼: ਅ:a ਆ:aa ਇ:i ਈ:ee ਉ:u ਊ:oo ਏ:e ਐ:ai ਓ:o ਔ:au",
  "੧:1 ੨:2 ੩:3 ੪:4 ੫:5 ੬:6 ੭:7 ੮:8 ੯:9 ੦:0",
];
const SYMBOLS = '( ) [ ] { } : , . " = + - * / % < > _ #';

/** The box for the program's question, while the user is typing in it. */
const answerBox = () => (document.activeElement?.matches("#output input") ? document.activeElement : null);

function editAnswer(box, start, end, text) {
  box.setRangeText(text, start, end, "end");
  box.dispatchEvent(new Event("input"));
}

/** Types text at the caret, as if from a keyboard. */
function type(text) {
  const box = answerBox();
  if (box) return editAnswer(box, box.selectionStart, box.selectionEnd, text);
  if (pending) accept();
  replace(code.selectionStart, code.selectionEnd, text);
  changed();
}

function key(label, action, { hint = null, name = "" } = {}) {
  const button = element("button", { type: "button" }, element("span", {}, label));
  if (hint !== null) button.append(element("small", {}, hint || "\u00a0"));
  if (name) button.setAttribute("aria-label", name);
  button.addEventListener("pointerdown", (e) => e.preventDefault());
  button.addEventListener("click", action);
  return button;
}

function backspace() {
  if (pending) setPending(null);
  const box = answerBox();
  const { selectionStart: a, selectionEnd: b, value } = box ?? code;
  if (b === 0) return;
  // One code point at a time, so a wrong vowel sign can be fixed on its own.
  const previous = [...value.slice(0, a)].at(-1) ?? "";
  const from = a === b ? a - previous.length : a;
  if (box) return editAnswer(box, from, b, "");
  replace(from, b, "");
  changed();
}

/** What usually follows a word, so the next tap can be the interesting part. */
function withEnding(kind, id, text) {
  if (kind === "Builtin") return `${text}(`;
  if (["else", "try", "finally"].includes(id)) return `${text}:`;
  if (["break", "continue", "pass", "true", "false", "none"].includes(id)) return text;
  return kind === "Keyword" ? `${text} ` : text;
}

function buildKeyboard() {
  const isSign = (c) => /^\p{M}$/u.test(c);
  for (const row of LETTERS) {
    const keys = row.split(" ").map((item) => {
      const [letter, hint] = item.split(":");
      return key(isSign(letter) ? `◌${letter}` : letter, () => type(letter), { hint });
    });
    $("letters").append(element("div", { className: "keys", lang: "pa" }, ...keys));
  }
  $("letters").append(
    element("div", { className: "keys" },
      ...SYMBOLS.split(" ").map((s) => key(s, () => type(s)))),
  );
  $("actions").append(
    key("space", () => type(" ")),
    key("new line", () => (answerBox() ? answerBox().form.requestSubmit() : newLine())),
    key("⌫", backspace, { name: "Delete the last letter" }),
  );
  for (const kinds of [["Builtin"], ["Keyword"], ["Type"]]) {
    const keys = WORDS.filter(([kind]) => kinds.includes(kind)).map(([kind, , id, text]) =>
      key(text, () => type(withEnding(kind, id, text)), { hint: id.replace("_", " ") }));
    $("words").append(element("div", { className: "keys", lang: "pa" }, ...keys));
  }
}

function showKeyboard(on) {
  $("keyboard").hidden = !on;
  $("keyboard-toggle").setAttribute("aria-expanded", String(on));
  $("keyboard-toggle").textContent = on ? "Hide keyboard" : "Show keyboard";
  // On a phone, the on-screen keyboard replaces the built-in one.
  code.inputMode = on && matchMedia("(pointer: coarse)").matches ? "none" : "";
}
$("keyboard-toggle").addEventListener("click", () => {
  showKeyboard($("keyboard").hidden);
  saved.set("sapp-keyboard", String(!$("keyboard").hidden));
});

const tabs = [$("tab-letters"), $("tab-words")];
function selectTab(chosen) {
  for (const tab of tabs) {
    tab.setAttribute("aria-selected", String(tab === chosen));
    tab.tabIndex = tab === chosen ? 0 : -1;
    $(tab.getAttribute("aria-controls")).hidden = tab !== chosen;
  }
}
for (const tab of tabs) {
  tab.addEventListener("click", () => selectTab(tab));
  tab.addEventListener("keydown", (e) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    const other = tabs[1 - tabs.indexOf(tab)];
    selectTab(other);
    other.focus();
  });
}

// ------------------------------------------------------------------- running

let worker = null;
/** The current run: { source, answers, fresh, stderr }, or null. */
let current = null;
let slow = 0;

function startWorker() {
  worker = new Worker("./worker.js", { type: "module" });
  worker.onmessage = ({ data }) => receive[data.type](data);
  worker.onerror = () => receive.failed({ message: "" });
}

const note = (text, cls = "") => output.append(element("p", { className: `note ${cls}` }, text));

function setRunning(on) {
  clearTimeout(slow);
  const show = (stop) => {
    $("run").replaceChildren(
      element("span", { lang: "pa" }, stop ? "ਰੋਕੋ" : "ਚਲਾਓ"), stop ? " Stop" : " Run");
    $("run").dataset.stop = stop ? "yes" : "";
  };
  // Most programs end at once; only longer ones need a Stop button.
  if (on) slow = setTimeout(show, 200, true);
  else show(false);
}

/** Runs the program with the answers given so far. */
function runAgain() {
  current.fresh = true;
  current.stderr = "";
  setRunning(true);
  worker.postMessage({ type: "run", source: current.source, answers: current.answers });
}

function start() {
  if (current?.running) stop();
  current = { source: code.value, answers: [], running: true };
  runAgain();
  // On a phone the output is below the editor.
  if (output.getBoundingClientRect().top > innerHeight - 120) {
    code.blur();
    output.parentElement.scrollIntoView({ block: "nearest" });
  }
}

function stop() {
  worker.terminate();
  startWorker();
  current = null;
  setRunning(false);
}

/** Clears the last run's output, once this run has something to show. */
function clearOnce() {
  if (current.fresh) output.replaceChildren();
  current.fresh = false;
}

function askForInput() {
  const input = element("input", { type: "text", autocomplete: "off", autocapitalize: "none", spellcheck: false });
  input.setAttribute("aria-label", "Answer the program's question");
  const form = element("form", {}, input, element("button", {}, "Enter"));
  const send = (answer) => {
    if (!current) return;
    current.answers.push(answer);
    current.running = true;
    runAgain();
  };
  const converted = () => ($("phonetic").checked ? inGurmukhi(input.value) : input.value);
  // Show what will be sent, and let the user send the English letters instead.
  const help = element("p", { className: "note answer", hidden: true });
  help.setAttribute("aria-live", "polite");
  const update = () => {
    help.hidden = converted() === input.value;
    const asTyped = element("button", { type: "button" }, `Send “${input.value}” instead`);
    asTyped.addEventListener("click", () => send(input.value));
    help.replaceChildren("Sends ", element("b", { lang: "pa" }, converted()), " ", asTyped);
  };
  input.addEventListener("input", update);
  $("phonetic").addEventListener("change", () => input.isConnected && update());
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    send(converted());
  });
  output.append(form, help);
  input.focus({ preventScroll: true });
  form.scrollIntoView({ block: "nearest" });
}

const receive = {
  ready() {},
  failed({ message }) {
    setRunning(false);
    current = null;
    output.replaceChildren();
    note(`Sapp could not be loaded. Check your connection and reload the page. ${message}`, "english");
  },
  output({ pieces }) {
    if (!current) return;
    clearOnce();
    for (const [kind, text] of pieces) {
      if (kind === "err") current.stderr += text;
      output.append(element("span", { className: kind }, text));
    }
    output.scrollTop = output.scrollHeight;
  },
  end({ reason, message }) {
    if (!current) return;
    clearOnce();
    current.running = false;
    setRunning(false);
    if (reason === "input") {
      askForInput();
      return;
    }
    const english = current.stderr && explain(current.stderr, FILE);
    if (english) note(`In English: ${english}`, "english");
    if (reason === "limit") note("Stopped: the program printed too much.", "english");
    if (reason === "stack") note("Stopped: the program's data is nested too deeply for the browser.", "english");
    if (reason === "crash") note(`Sapp itself failed. Please report this on GitHub. ${message}`, "english");
    if (!output.hasChildNodes()) note("The program finished without printing anything.");
    output.scrollTop = output.scrollHeight;
    current = null;
  },
  formatted({ text, error }) {
    if (text === undefined) {
      output.replaceChildren(element("span", { className: "err" }, error));
      const english = explain(error, FILE);
      if (english) note(`In English: ${english}`, "english");
      return;
    }
    if (text === code.value) return toast("Already tidy");
    const line = code.value.slice(0, code.selectionStart).split("\n").length;
    replace(0, code.value.length, text);
    const at = text.split("\n").slice(0, line).join("\n").length;
    code.setSelectionRange(at, at);
    changed();
    toast("Formatted");
  },
};

$("run").addEventListener("click", () => {
  if ($("run").dataset.stop) {
    stop();
    note("Stopped.");
  } else start();
});
$("format").addEventListener("click", () => {
  if (current?.running) return;
  worker.postMessage({ type: "format", source: code.value });
});

// ------------------------------------------------------- examples and sharing

for (const [name, english] of EXAMPLES) {
  $("examples").append(element("option", { value: name }, `${name.replace("_", " ")} – ${english}`));
}
async function example(name) {
  const response = await fetch(`./examples/${encodeURIComponent(name)}.sapp`).catch(() => null);
  return response?.ok ? response.text() : null;
}
$("examples").addEventListener("change", async () => {
  const name = $("examples").value;
  $("examples").value = "";
  if (!name) return;
  const text = await example(name);
  if (text === null) return toast("Could not load the example");
  load(text);
  saved.set("sapp-code", text);
  start();
});

const through = async (bytes, stream) =>
  new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());

async function pack(text) {
  const bytes = await through(new TextEncoder().encode(text), new CompressionStream("deflate-raw"));
  return btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""))
    .replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

async function unpack(text) {
  const bytes = Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
  return new TextDecoder().decode(await through(bytes, new DecompressionStream("deflate-raw")));
}

$("share").addEventListener("click", async () => {
  history.replaceState(null, "", `#code=${await pack(code.value)}`);
  try {
    await navigator.clipboard.writeText(location.href);
    toast("Link copied. It opens this program.");
  } catch {
    toast("Copy the link from the address bar. It opens this program.");
  }
});

/** A shared program is not saved until it is edited, so it never replaces a draft. */
async function firstProgram() {
  const shared = /^#code=([\w-]+)$/.exec(location.hash);
  if (shared) {
    try {
      return await unpack(shared[1]);
    } catch {
      toast("This link is damaged, so its program could not be opened.");
    }
  }
  return saved.get("sapp-code") || (await example(EXAMPLES[0][0])) || "";
}

buildKeyboard();
showKeyboard((saved.get("sapp-keyboard") ?? String(innerWidth > 860)) === "true");
startWorker();
firstProgram().then((text) => {
  if (!code.value) load(text);
  draw();
});
note("Press Run to see what the program prints.");
