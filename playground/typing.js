// Typing help: turns a word typed in English letters into Gurmukhi.
//
// Three sources, best first:
//   1. Sapp's own words, by English name (print) or by sound (likho).
//   2. Common Punjabi words whose spelling cannot be guessed from the sound.
//   3. Letter-by-letter transliteration, with a few alternatives.
import { WORDS } from "./words.js";

// ------------------------------------------------------------ transliteration

const CONSONANTS = {
  chh: "ਛ", kh: "ਖ", gh: "ਘ", ch: "ਚ", jh: "ਝ", Th: "ਠ", Dh: "ਢ", th: "ਥ",
  dh: "ਧ", ph: "ਫ", bh: "ਭ", sh: "ਸ਼", rh: "ੜ", k: "ਕ", g: "ਗ", c: "ਕ", j: "ਜ",
  T: "ਟ", D: "ਡ", N: "ਣ", R: "ੜ", L: "ਲ਼", t: "ਤ", d: "ਦ", n: "ਨ", p: "ਪ",
  f: "ਫ਼", b: "ਬ", m: "ਮ", y: "ਯ", r: "ਰ", l: "ਲ", v: "ਵ", w: "ਵ", s: "ਸ",
  h: "ਹ", z: "ਜ਼", q: "ਕ", x: "ਕਸ",
};
// Spelling → [vowel sign, independent vowel].
const VOWELS = {
  aa: ["ਾ", "ਆ"], ee: ["ੀ", "ਈ"], ii: ["ੀ", "ਈ"], oo: ["ੂ", "ਊ"], uu: ["ੂ", "ਊ"],
  ai: ["ੈ", "ਐ"], au: ["ੌ", "ਔ"], ou: ["ੌ", "ਔ"],
  a: ["", "ਅ"], i: ["ਿ", "ਇ"], u: ["ੁ", "ਉ"], e: ["ੇ", "ਏ"], o: ["ੋ", "ਓ"],
};
const LONG = { a: "aa", i: "ee", u: "oo", A: "aa", I: "ee", U: "oo", E: "ai", O: "au" };
const RETROFLEX = { t: "T", th: "Th", d: "D", dh: "Dh", n: "N", r: "R", l: "L" };
const STOPS = new Set(["k", "kh", "g", "gh", "ch", "chh", "j", "jh", "t", "th", "d", "dh", "T", "Th", "D", "Dh"]);
const LIPS = new Set(["p", "ph", "b", "bh"]);
const CAPITALS = "TDNRLAIUEO";

const isVowel = (t) => t !== undefined && t in VOWELS;
const isConsonant = (t) => t !== undefined && t in CONSONANTS;

/** Splits a word into the letter groups of the tables above. */
function letters(word) {
  const out = [];
  let i = 0;
  while (i < word.length) {
    let taken = null;
    for (const n of [3, 2, 1]) {
      const part = word.slice(i, i + n);
      if (part.length === n && (part in CONSONANTS || part in VOWELS)) {
        taken = part;
        break;
      }
    }
    if (taken === null) {
      const c = word[i];
      if (CAPITALS.includes(c)) taken = LONG[c];
      else if (/[A-Z]/.test(c)) {
        // A capital with no meaning of its own, as in "Punjab".
        word = word.slice(0, i) + c.toLowerCase() + word.slice(i + 1);
        continue;
      } else taken = c;
      out.push(taken);
      i += 1;
      continue;
    }
    out.push(taken);
    i += taken.length;
  }
  return out;
}

/** Whether `a` then `b` is a doubled consonant (kk, kkh, cch), written with an addak. */
const isDouble = (a, b) =>
  isConsonant(a) && isConsonant(b) &&
  (a === b || b === `${a}h` || (a === "c" && b.startsWith("ch")) || (a === "ch" && b === "chh"));

function spell(tokens, nasalize) {
  let out = "";
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    const prev = tokens[i - 1];
    const next = tokens[i + 1];
    if (isVowel(t)) {
      let v = t;
      // Short vowels are long at the end of a word, and `a` before a vowel.
      const last = next === undefined && i > 0;
      if (t in LONG && (last || (t === "a" && isVowel(next)))) v = LONG[t];
      out += VOWELS[v][isConsonant(prev) ? 0 : 1];
      continue;
    }
    if (!isConsonant(t)) {
      out += t;
      continue;
    }
    const inside = isVowel(prev);
    if (inside && isDouble(t, next)) {
      out += t === "n" || t === "m" ? "ੰ" : "ੱ";
      continue;
    }
    const nasal = (t === "n" && STOPS.has(next)) || (t === "m" && LIPS.has(next));
    if (nasal && inside && nasalize) {
      // Tippi after short vowels and ੂ, bindi after the others.
      const short = prev === "a" || prev === "i" || prev === "u" || prev === "oo" || prev === "uu";
      out += short && !out.endsWith("ਉ") && !out.endsWith("ਊ") ? "ੰ" : "ਂ";
      continue;
    }
    out += CONSONANTS[t];
    // ਪ੍ਰ, ਸ੍ਰ …: r joins a consonant that starts the word or a cluster.
    if (next === "r" && isVowel(tokens[i + 2]) && !inside && t !== "r" && t !== "rh" && t !== "R") {
      out += "੍";
    }
  }
  return out;
}

/** The likely Gurmukhi spellings of a word, best first. */
export function transliterate(word) {
  const options = [];
  const add = (text) => {
    if (!options.includes(text)) options.push(text);
  };
  const parts = word.split("_").map(letters);
  const all = (change, nasalize = true) =>
    parts.map((p) => spell(change ? change(p) : p, nasalize)).join("_");
  add(all());
  // nahin → ਨਹੀਂ: a final n is often only a nasal sound.
  if (/[aeiou]n$/i.test(word) && word.length > 2) {
    const text = parts.map((p) => spell(p.slice(0, p.at(-1) === "n" ? -1 : undefined), true)).join("_");
    add(text + (/[ੁੂ]$/.test(text) ? "ੰ" : "ਂ"));
  }
  add(all(null, false));
  for (const plain of ["t", "th", "d", "dh", "r", "n", "l"]) {
    add(all((p) => p.map((t) => (t === plain ? RETROFLEX[plain] : t))));
  }
  return options.map((o) => o.normalize("NFC"));
}

// --------------------------------------------------------------- word lists

// Everyday words that the rules above would misspell.
const COMMON = {
  akal: "ਅਕਾਲ", sri: "ਸ੍ਰੀ", shri: "ਸ਼੍ਰੀ", punjab: "ਪੰਜਾਬ", panjab: "ਪੰਜਾਬ",
  punjabi: "ਪੰਜਾਬੀ", panjabi: "ਪੰਜਾਬੀ", duniya: "ਦੁਨੀਆ", dunia: "ਦੁਨੀਆ",
  nam: "ਨਾਮ", name: "ਨਾਮ", main: "ਮੈਂ", mein: "ਮੈਂ", tusi: "ਤੁਸੀਂ", tusin: "ਤੁਸੀਂ",
  asi: "ਅਸੀਂ", asin: "ਅਸੀਂ", ki: "ਕੀ", kiven: "ਕਿਵੇਂ", kiddan: "ਕਿੱਦਾਂ", ho: "ਹੋ",
  shukria: "ਸ਼ੁਕਰੀਆ", shukriya: "ਸ਼ੁਕਰੀਆ", dhanvad: "ਧੰਨਵਾਦ", dhannvaad: "ਧੰਨਵਾਦ",
  namaste: "ਨਮਸਤੇ", ji: "ਜੀ", ek: "ਇੱਕ", ikk: "ਇੱਕ", ik: "ਇੱਕ", do: "ਦੋ", tin: "ਤਿੰਨ",
  char: "ਚਾਰ", panj: "ਪੰਜ", chhe: "ਛੇ", satt: "ਸੱਤ", atth: "ਅੱਠ", nau: "ਨੌਂ",
  das: "ਦਸ", ginti: "ਗਿਣਤੀ", nateeja: "ਨਤੀਜਾ", natija: "ਨਤੀਜਾ", umar: "ਉਮਰ",
  pani: "ਪਾਣੀ", khana: "ਖਾਣਾ", bhasha: "ਭਾਸ਼ਾ", shabad: "ਸ਼ਬਦ", kitab: "ਕਿਤਾਬ",
  ghar: "ਘਰ", pind: "ਪਿੰਡ", shehar: "ਸ਼ਹਿਰ", kutta: "ਕੁੱਤਾ", billi: "ਬਿੱਲੀ",
  kali: "ਕਲੀ", jota: "ਜੋਟਾ", jotta: "ਜੋਟਾ", janvar: "ਜਾਨਵਰ", sapp: "ਸੱਪ", punjabian: "ਪੰਜਾਬੀਆਂ", kaur: "ਕੌਰ", singh: "ਸਿੰਘ",
  amritsar: "ਅੰਮ੍ਰਿਤਸਰ", ludhiana: "ਲੁਧਿਆਣਾ", program: "ਪ੍ਰੋਗਰਾਮ", computer: "ਕੰਪਿਊਟਰ",
  // By convention, not a keyword: the first parameter of a method.
  self: "ਆਪ",
};

/** Sapp's words by what a person might type: [typed, Gurmukhi, English]. */
const code = [];
const members = [];
/** The same words by sound only, for text and comments. */
const sounds = [];
/** Gurmukhi → English name, for highlighting and translations. */
export const ENGLISH = new Map();

const byId = (id) => WORDS.find(([kind, , i]) => kind === "Keyword" && i === id)[3];
for (const [kind, , id, text, roman] of WORDS) {
  if (kind === "Reserved") continue;
  const isMember = kind === "Method" || kind === "ModuleMember";
  const english = kind === "SpecialMethod" ? `__${id}__` : id.replace(/^(not|is)_/, "$1 ");
  if (!isMember || !ENGLISH.has(text)) ENGLISH.set(text, english);
  const list = isMember ? members : code;
  list.push([english.toLowerCase(), text, english]);
  if (roman && kind !== "SpecialMethod") list.push([roman.toLowerCase(), text, english]);
  if (kind !== "Keyword") continue;
  // Phrase keywords can also be typed one word at a time.
  const [heard, written] = [roman.split(" "), text.split(" ")];
  heard.forEach((r, i) => {
    sounds.push([r, written[i], ""]);
    if (heard.length > 1) code.push([r, written[i], ""]);
  });
}
code.push(["elif", `${byId("else")} ${byId("if")}`, "elif"]);

const unique = (options) => {
  const seen = new Set();
  return options.filter((o) => !seen.has(o.text) && seen.add(o.text));
};

/**
 * Suggestions for the word typed so far, best first; the last one is always
 * the word as typed. `where` is "code", "member" (after a dot) or "text"
 * (inside quotes or a comment).
 */
export function suggest(word, where = "code") {
  const key = word.toLowerCase();
  const lists = { code: [code, members], member: [members, code], text: [sounds, []] }[where];
  const options = [];
  const push = (text, english = "") => options.push({ text, english });
  for (const [typed, text, english] of lists[0]) if (typed === key) push(text, english);
  if (Object.hasOwn(COMMON, key)) push(COMMON[key]);
  if (where === "member") for (const [typed, text, english] of code) if (typed === key) push(text, english);
  const guesses = transliterate(word);
  push(guesses[0]);
  if (where !== "text" && key.length > 1) {
    for (const [typed, text, english] of lists.flat()) {
      if (typed.startsWith(key) && typed !== key) push(text, english);
    }
  }
  // A lone x is almost always a variable name, and has no good spelling.
  if (key === "x" && where !== "text") options.unshift({ text: word, english: "" });
  const words = unique(options).slice(0, 5);
  const alternatives = guesses.slice(1).map((text) => ({ text, english: "" }));
  const best = unique([...words, ...alternatives]).slice(0, 6);
  return unique([...best, { text: word, english: "", asTyped: true }]);
}

/** A line of text with its English-letter words in Gurmukhi (1e5 is a number). */
export function inGurmukhi(line) {
  return line.replace(/(?<![\p{L}\p{M}\p{N}_])[A-Za-z]+/gu, (word) => suggest(word, "text")[0].text);
}

/** Sapp keywords typed in Python's order: `not in` is ਵਿੱਚ ਨਹੀਂ. */
export function phraseBefore(before, word) {
  const not = byId("not");
  if (word.toLowerCase() === "in" && before.endsWith(`${not} `)) {
    return { text: byId("not_in"), eat: not.length + 1 };
  }
  return null;
}
