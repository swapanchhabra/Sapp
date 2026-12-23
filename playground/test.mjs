// Tests for the playground: node --test playground/test.mjs
// Run playground/build.sh first.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { EXAMPLES } from "./examples.js";
import { explain, highlight, translate, whereIs } from "./language.js";
import { FILE, formatProgram, runProgram } from "./runner.js";
import { inGurmukhi, phraseBefore, suggest, transliterate } from "./typing.js";

const at = (path) => new URL(path, import.meta.url);
const module = new WebAssembly.Module(readFileSync(at("sapp.wasm")));

function run(source, answers = []) {
  const text = { out: "", err: "", in: "", flush: "" };
  const result = runProgram(module, source, answers, (kind, t) => (text[kind] += t));
  return { ...result, ...text };
}

test("letters typed in English become Gurmukhi", () => {
  const expected = {
    mera: "ਮੇਰਾ", naam: "ਨਾਮ", pakka: "ਪੱਕਾ", kutta: "ਕੁੱਤਾ", rang: "ਰੰਗ", singh: "ਸਿੰਘ",
    shaant: "ਸ਼ਾਂਤ", lamba: "ਲੰਬਾ", liao: "ਲਿਆਓ", guru: "ਗੁਰੂ", harpreet: "ਹਰਪ੍ਰੀਤ",
    bhaai: "ਭਾਈ", jassi: "ਜੱਸੀ", mera_naam: "ਮੇਰਾ_ਨਾਮ", baccha: "ਬੱਚਾ", amma: "ਅੰਮਾ",
  };
  for (const [typed, text] of Object.entries(expected)) {
    assert.equal(transliterate(typed)[0], text.normalize("NFC"), typed);
  }
});

test("Sapp's words are found by English name and by sound", () => {
  const first = (word, where) => suggest(word, where)[0].text;
  assert.equal(first("print"), "ਲਿਖੋ");
  assert.equal(first("likho"), "ਲਿਖੋ");
  assert.equal(first("True"), "ਸੱਚ");
  assert.equal(first("elif"), "ਨਹੀਂ ਤਾਂ ਜੇ");
  assert.equal(first("taan"), "ਤਾਂ");
  assert.equal(first("append", "member"), "ਜੋੜੋ");
  assert.equal(first("__init__"), "__ਸ਼ੁਰੂ__");
  assert.notEqual(first("print", "text"), "ਲਿਖੋ");
  assert.equal(suggest("hello").at(-1).text, "hello");
  assert.equal(phraseBefore("x ਨਹੀਂ ", "in").text, "ਵਿੱਚ ਨਹੀਂ");
  assert.equal(phraseBefore("x ", "in"), null);
});

test("answers typed in English letters become Gurmukhi", () => {
  assert.equal(inGurmukhi("kali"), "ਕਲੀ");
  assert.equal(inGurmukhi("Jota"), "ਜੋਟਾ");
  assert.equal(inGurmukhi("mera naam 25"), "ਮੇਰਾ ਨਾਮ 25");
  for (const same of ["", "25", "-3.5", "1e5", "ਕਲੀ", "?!"]) assert.equal(inGurmukhi(same), same);
});

test("odd input never breaks the typing help", () => {
  for (const word of ["", "_", "__", "zzz", "constructor", "__proto__", "aeiou", "n", "nn", "TTT", "a1b2"]) {
    for (const where of ["code", "member", "text"]) assert.ok(suggest(word, where).length > 0, word);
  }
});

test("a program typed in English letters runs", () => {
  const typed = 'for n in range(1, 3):\n    if n == 1:\n        print("sat", n)\n    else:\n        print(len("ਪੰਜਾਬ"))\n';
  let source = "";
  for (const part of typed.split(/([A-Za-z_]+)/)) {
    source += /^[A-Za-z_]+$/.test(part) ? suggest(part, whereIs(source))[0].text : part;
  }
  assert.equal(run(source).out, "ਸਤ 1\n3\n");
});

test("where the caret is", () => {
  assert.equal(whereIs('ਲਿਖੋ("ਸਤ '), "text");
  assert.equal(whereIs('ਲਿਖੋ("ਸਤ") '), "code");
  assert.equal(whereIs('ਲਿਖੋ("ਸਤ"'), "code");
  assert.equal(whereIs('ਲਿਖੋ("a\\"'), "text");
  assert.equal(whereIs('"'), "text");
  assert.equal(whereIs('"a\\'), "text");
  assert.equal(whereIs("# ਟਿੱਪਣੀ "), "text");
  assert.equal(whereIs("ਸੂਚੀ_੧."), "member");
});

test("highlighting keeps the text and marks keywords", () => {
  const source = 'ਜੇ ਨ == ੦:  # ਸਿਫ਼ਰ\n    ਲਿਖੋ("ਹਾਂ")\n';
  const pieces = highlight(source);
  assert.equal(pieces.map(([, t]) => t).join(""), source);
  assert.deepEqual(pieces.filter(([c]) => c).map(([c]) => c), ["k", "n", "c", "b", "t"]);
});

test("examples run, and the page lists every one", () => {
  const files = readdirSync(at("../examples/")).map((f) => f.normalize("NFC"));
  const names = files.filter((f) => f.endsWith(".sapp")).map((f) => f.slice(0, -5));
  assert.deepEqual(EXAMPLES.map(([name]) => name).sort(), names.sort());
  for (const name of names) {
    const input = files.includes(`${name}.in`)
      ? readFileSync(at(`../examples/${name}.in`), "utf8").trimEnd().split("\n")
      : [];
    const { reason, code, err } = run(readFileSync(at(`../examples/${name}.sapp`), "utf8"), input);
    assert.deepEqual([reason, code, err], ["done", 0, ""], name);
  }
});

test("a question pauses the program until it is answered", () => {
  const source = 'ਨ = ਪੁੱਛੋ("ਨਾਮ? ")\nਮ = ਪੁੱਛੋ()\nਲਿਖੋ(ਨ + ਮ)\n';
  assert.deepEqual([run(source).reason, run(source).out], ["input", "ਨਾਮ? "]);
  assert.equal(run(source, ["ਕ"]).reason, "input");
  const end = run(source, ["ਕ", "ਖ"]);
  assert.deepEqual([end.reason, end.out], ["done", "ਨਾਮ? ਕਖ\n"]);
});

test("runaway programs end", () => {
  assert.equal(run("ਜਦੋਂ ਤੱਕ ਸੱਚ:\n    ਲਿਖੋ(੧)\n").reason, "limit");
  const deep = run("ਕਾਰਜ f(n):\n    ਮੋੜੋ f(n + 1)\nf(0)\n");
  assert.equal(deep.code, 1);
  assert.match(explain(deep.err, FILE), /^RecursionError: recursion too deep/);
});

test("recursion in a default argument raises a catchable Sapp error", () => {
  const result = run("ਕਾਰਜ f(x=f()):\n    ਛੱਡੋ\nਕੋਸ਼ਿਸ਼:\n    f()\nਫੜੋ ਦੁਹਰਾਓ_ਗਲਤੀ:\n    ਲਿਖੋ(੧)\n");
  assert.deepEqual([result.reason, result.code, result.out], ["done", 0, "1\n"]);
});

test("files live in memory", () => {
  const { out, err } = run(
    'ਨਾਲ ਖੋਲ੍ਹੋ("a.txt", "ਲ") ਵਜੋਂ ਫ:\n    ਫ.ਲਿਖੋ("ਕ")\nਨਾਲ ਖੋਲ੍ਹੋ("a.txt", "ਜ") ਵਜੋਂ ਫ:\n    ਫ.ਲਿਖੋ("ਖ")\n' +
      'ਨਾਲ ਖੋਲ੍ਹੋ("a.txt") ਵਜੋਂ ਫ:\n    ਲਿਖੋ(ਫ.ਪੜ੍ਹੋ())\nਖੋਲ੍ਹੋ("b.txt")\n',
  );
  assert.equal(out, "ਕਖ\n");
  assert.match(explain(err, FILE), /b\.txt.*\(line 7\)/);
});

test("errors are explained in English", () => {
  const english = (source) => explain(run(source).err, FILE);
  assert.equal(english("ਜੇ ਸੱਚ\n    ਛੱਡੋ\n"), "expected ':' here (line 1)");
  assert.equal(english("ਲਿਖੋ(੧ / ੦)\n"), "ZeroDivisionError: division by zero (line 1)");
  assert.equal(
    english('ਕ = ੧\nਲਿਖੋ(ਕ + "ਖ")\n'),
    "TypeError: '+' is not supported between ਪੂਰਨ (int) and ਲਿਖਤ (str) (line 2)",
  );
  assert.equal(english('ਸੁੱਟੋ ਗਲਤੀ("ਮੇਰਾ ਸੁਨੇਹਾ")\n'), "Exception (line 1)");
  assert.equal(translate("ਕੁਝ ਹੋਰ"), null);
});

test("formatting", () => {
  assert.deepEqual(formatProgram(module, "ਕ=੧\n"), { text: "ਕ = ੧\n" });
  assert.match(formatProgram(module, 'ਕ = "\n').error, /E0002/);
});
