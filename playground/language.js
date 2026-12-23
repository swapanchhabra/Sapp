// What the page needs to know about Sapp source and messages: syntax
// highlighting, and English translations of diagnostics.
import { MESSAGES, WORDS } from "./words.js";
import { ENGLISH } from "./typing.js";

const NUKTA = /਼/g;
const CLASS = {
  Keyword: "k", Reserved: "k", Builtin: "b", Type: "b", Exception: "b",
  SpecialMethod: "b", Module: "b",
};

/** Nukta-folded word → highlight class (phrase keywords one word at a time). */
const classes = new Map();
for (const [kind, , , text] of WORDS) {
  if (kind in CLASS) for (const w of text.split(" ")) classes.set(w.replace(NUKTA, ""), CLASS[kind]);
}

const TOKEN = new RegExp(
  [
    /(?<c>#[^\n]*)/,
    /(?<t>"""[^]*?(?:"""|$)|'''[^]*?(?:'''|$)|"(?:\\.|\\$|[^"\\\n])*"?|'(?:\\.|\\$|[^'\\\n])*'?)/,
    /(?<n>\d[\d_.]*|[੦-੯][੦-੯_.]*)/,
    /(?<w>[\p{L}_][\p{L}\p{M}\p{N}_]*)/,
  ].map((r) => r.source).join("|"),
  "gu",
);

/** Splits source text into [class, text] pieces; class "" is plain. */
export function highlight(source) {
  const out = [];
  let end = 0;
  for (const m of source.matchAll(TOKEN)) {
    if (m.index > end) out.push(["", source.slice(end, m.index)]);
    const { c, t, n } = m.groups;
    const cls = c ? "c" : t ? "t" : n ? "n" : classes.get(m[0].normalize("NFC").replace(NUKTA, "")) ?? "";
    out.push([cls, m[0]]);
    end = m.index + m[0].length;
  }
  if (end < source.length) out.push(["", source.slice(end)]);
  return out;
}

/** Whether the end of `before` is in "code", after a dot ("member") or in "text". */
export function whereIs(before) {
  const last = highlight(before).at(-1);
  if (last?.[0] === "c") return "text";
  if (last?.[0] === "t") {
    const s = last[1];
    const quote = s.startsWith('"""') || s.startsWith("'''") ? s.slice(0, 3) : s[0];
    const closed = s.length >= 2 * quote.length && s.endsWith(quote) && !/(?<!\\)(\\\\)*\\$/.test(s.slice(0, -quote.length));
    return closed ? "code" : "text";
  }
  return before.endsWith(".") ? "member" : "code";
}

// ------------------------------------------------------- English translations

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const templates = MESSAGES.map(([punjabi, english]) => {
  const names = [];
  const pattern = punjabi
    .split(/(\{[a-z]+\})/)
    .map((part) => {
      if (!/^\{[a-z]+\}$/.test(part)) return escape(part);
      names.push(part);
      return "(.+?)";
    })
    .join("");
  return { regex: new RegExp(`^${pattern}$`, "u"), names, english };
});

/** The English text of one Punjabi message, or null if it is not Sapp's own. */
export function translate(message) {
  for (const { regex, names, english } of templates) {
    const m = regex.exec(message);
    if (!m) continue;
    // One pass, so that a value containing braces is not filled in again.
    return english.replace(/\{[a-z]+\}/g, (name) => {
      const value = m[names.indexOf(name) + 1];
      return ENGLISH.has(value) ? `${value} (${ENGLISH.get(value)})` : value;
    });
  }
  return null;
}

/** An English summary of what `sapp` wrote to stderr, or null. */
export function explain(stderr, file) {
  const lines = stderr.trimEnd().split("\n");
  const places = [...stderr.matchAll(new RegExp(`${escape(file)}\\D*(\\d+)`, "gu"))];
  const line = places.length ? ` (line ${places.at(-1)[1]})` : "";
  const compile = /^\S+\[E\d+\]: (.*)$/u.exec(lines[0]);
  if (compile) {
    const text = translate(compile[1]);
    return text && text + line;
  }
  const [, name, message] = /^([^\s:]+)(?:: (.*))?$/u.exec(lines.at(-1)) ?? [];
  const english = ENGLISH.get(name);
  const text = message && translate(message);
  if (!english && !text) return null;
  return [english, text].filter(Boolean).join(": ") + line;
}
