# ਸੱਪ (Sapp) Language Specification — v0.1 (draft)

> Status: **draft for review**. Items marked **🔎 REVIEW** are decisions made by
> default that still need the maintainer's confirmation.
> The keyword and built-in names live in [`keywords.toml`](keywords.toml), which is
> the single source of truth; this document refers to keywords by their Gurmukhi
> form and their `id` from that file.

---

## 0. What Sapp is

Sapp (ਸੱਪ, "snake") is a general-purpose, dynamically typed programming language
whose syntax is modelled on Python and whose keywords, built-ins, error messages
and documentation are in Punjabi (Gurmukhi script).

Sapp is implemented from scratch in Rust. It does **not** translate to or run on
Python, and it is not compatible with Python libraries.

### Design principles

1. **Punjabi first.** Every word a user sees (keywords, built-ins, errors, docs)
   is Punjabi. English appears only as glosses in documentation.
2. **Python-shaped.** A Python programmer should be able to read Sapp code by
   swapping words. We depart from Python only where Punjabi grammar reads more
   naturally (postpositions such as `ਤੋਂ`, `ਵਿੱਚ ਨਹੀਂ`) or where Python has a
   well-known footgun.
3. **What you see is what you count.** Text is measured in the letters a reader
   sees (grapheme clusters), not in hidden Unicode code points.
4. **Spec before code.** Behaviour is defined here and pinned by the conformance
   test suite. Both engines (the tree-walking interpreter and the bytecode VM)
   must pass the same suite.
5. **No panics on user input.** Every bad program produces a Punjabi diagnostic,
   never a crash of the engine.

### Version 0.1 scope

v0.1 is the smallest useful language: variables, numbers, text, lists, tuples,
dicts, sets, control flow, functions, classes with single inheritance,
exceptions, and modules. See §8 for what is deliberately left out.

---

## 1. Notation

- Grammar is written in EBNF: `{ x }` = zero or more, `[ x ]` = optional,
  `|` = alternative, `"x"` = literal punctuation.
- Keyword tokens are written in UPPER CASE by their `id` from `keywords.toml`
  (for example `IF` is `ਜੇ`, `ELSE` is `ਨਹੀਂ ਤਾਂ`).

---

## 2. Source text

### 2.1 Encoding and normalization
- Source files are UTF-8 with the extension `.sapp`. A leading BOM is ignored.
- Before lexing, the whole file is converted to **Unicode NFC**. All positions in
  diagnostics refer to the original file (the lexer keeps a mapping).
- Invalid UTF-8 is error `E0007`.

### 2.2 Lines
- A line ends at `\n` or `\r\n`.
- Inside `( )`, `[ ]` and `{ }`, line breaks are ignored (implicit line joining).
- Backslash line continuation is **not** supported in v0.1.

### 2.3 Indentation
- Indentation uses **spaces only**. A tab in leading whitespace is error `E0003`.
- The lexer emits `INDENT` / `DEDENT` tokens using a stack of indentation widths,
  like Python. A dedent to a width that is not on the stack is error `E0004`.
- 4 spaces per level is the recommended style (enforced by the formatter, not
  the language).
- Blank lines and comment-only lines do not affect indentation.

### 2.4 Comments
- `#` starts a comment that runs to the end of the line.

---

## 3. Lexical elements

### 3.1 Identifiers
- An identifier starts with a character that has the Unicode property
  `XID_Start` or `_`, followed by characters with `XID_Continue`
  (Unicode UAX #31). This covers Gurmukhi letters, vowel signs (ਾ ਿ ੀ ੁ ੂ ੇ ੈ ੋ ੌ),
  tippi (ੰ), bindi (ਂ), addak (ੱ), virama (੍) and nukta (਼).
- Identifiers are compared after NFC. User-defined names are **not**
  nukta-folded: `ਸ਼ਹਿਰ` and `ਸਹਿਰ` are different names.
- Latin letters are allowed in identifiers (useful for mixing in technical names),
  but all keywords and built-ins are Gurmukhi.
- Zero-width joiner / non-joiner (U+200D, U+200C) inside an identifier is error `E0008`.

### 3.2 Keywords
- The keyword set is defined in `keywords.toml`. Entries with `status = "active"`
  or `"reserved"`, plus the `phrase_components`, cannot be used as identifiers
  (error `E0107`).
- **Nukta folding:** when matching keywords, the lexer removes U+0A3C (nukta)
  from both sides before comparing. So `ਖਾਲੀ` and `ਖ਼ਾਲੀ` are the same keyword.
  A build-time check fails if two keywords become equal after folding.
- **Built-in names** (built-in functions, types, exceptions and special method
  names from `keywords.toml`) are also matched with nukta folding: `ਗਲਤੀ` and
  `ਗ਼ਲਤੀ` name the same built-in exception, `__ਸ਼ੁਰੂ__` and `__ਸੁਰੂ__` the same
  constructor. Folding applies only to the built-in scope (the "B" of §5.6):
  a name that is not found in the local, enclosing or global scope is looked up
  folded among the built-ins. User-defined names stay unfolded. A build-time
  check fails if two built-in names become equal after folding.

### 3.3 Phrase keywords
Some keywords are two words: `ਨਹੀਂ ਤਾਂ` (else), `ਜਦੋਂ ਤੱਕ` (while),
`ਵਿੱਚ ਨਹੀਂ` (not in), `ਹੈ ਨਹੀਂ` (is not).

- The lexer matches them **greedily** as one token when the two words are
  separated by one or more spaces on the same line (not across a line break).
- A phrase component used on its own (`ਤਾਂ`, `ਤੱਕ`, `ਜਦੋਂ`) is error `E0006`,
  with a suggestion of the full phrase.
- Consequence: `x ਵਿੱਚ ਨਹੀਂ y` always means "x not in y". To write "x in (not y)",
  use parentheses: `x ਵਿੱਚ (ਨਹੀਂ y)`.

### 3.4 Number literals
- Digits may be ASCII `0–9` or Gurmukhi `੦–੯`. A single literal must use one digit
  system only; mixing is error `E0005`.
- Integer: `digits { ["_"] digits }`, for example `੧੦੦੦`, `੧_੦੦੦`, `1_000`.
- Float: `digits "." digits`, for example `੩.੧੪`.
- Leading zeros on non-zero integers are not allowed (`੦੭` is error `E0009`).
- No hex, octal, binary or exponent forms in v0.1.

### 3.5 Text (string) literals
- Delimited by `"` or `'`; triple-quoted `"""…"""` / `'''…'''` may span lines.
- Escapes: `\n`, `\t`, `\\`, `\"`, `\'`, `\u{XXXX}` (1–6 hex digits). An unknown
  escape is error `E0010`. An unterminated literal is error `E0002`.
- No prefixes (raw, bytes, f-strings) in v0.1. **🔎 REVIEW:** the syntax for
  formatted text in v0.2 (for example `ਫ"…"`).

### 3.6 Operators and delimiters
```
+  -  *  /  //  %  **  ==  !=  <  >  <=  >=
=  +=  -=  *=  /=  //=  %=  **=
&  |  ^  ~  <<  >>
(  )  [  ]  {  }  ,  :  .  ;  ->
```

---

## 4. Grammar

```ebnf
file            = { NEWLINE | statement } EOF ;

statement       = compound_stmt | simple_stmts ;
simple_stmts    = simple_stmt { ";" simple_stmt } [ ";" ] NEWLINE ;
simple_stmt     = assignment | expr_stmt | return_stmt | raise_stmt
                | PASS | BREAK | CONTINUE
                | import_stmt | del_stmt | assert_stmt
                | global_stmt | nonlocal_stmt ;

assignment      = target_list "=" expression_list
                | target augassign expression
                | NAME ":" type_expr [ "=" expression ] ;     (* annotated *)
augassign       = "+=" | "-=" | "*=" | "/=" | "//=" | "%=" | "**=" ;
target_list     = target { "," target } [ "," ] ;
target          = NAME | primary "." NAME | primary "[" subscript "]"
                | "(" target_list ")" | "[" target_list "]" ;
expr_stmt       = expression_list ;

return_stmt     = RETURN [ expression_list ] ;
raise_stmt      = RAISE [ expression ] ;
del_stmt        = DEL target_list ;
assert_stmt     = ASSERT expression [ "," expression ] ;
global_stmt     = GLOBAL NAME { "," NAME } ;
nonlocal_stmt   = NONLOCAL NAME { "," NAME } ;

import_stmt     = IMPORT dotted_name [ AS NAME ] { "," dotted_name [ AS NAME ] }
                | dotted_name FROM IMPORT import_names ;
                  (* Punjabi order:  ਗਣਿਤ ਤੋਂ ਲਿਆਓ ਜੜ੍ਹ  =  from math import sqrt *)
import_names    = NAME [ AS NAME ] { "," NAME [ AS NAME ] }
                | "(" NAME [ AS NAME ] { "," NAME [ AS NAME ] } [ "," ] ")" ;
dotted_name     = NAME { "." NAME } ;

compound_stmt   = if_stmt | while_stmt | for_stmt | try_stmt
                | with_stmt | funcdef | classdef ;

if_stmt         = IF expression ":" block
                  { ELSE IF expression ":" block }      (* ਨਹੀਂ ਤਾਂ ਜੇ = elif *)
                  [ ELSE ":" block ] ;
while_stmt      = WHILE expression ":" block ;
for_stmt        = FOR target_list IN expression ":" block ;
try_stmt        = TRY ":" block
                  ( except_clause { except_clause } [ FINALLY ":" block ]
                  | FINALLY ":" block ) ;
except_clause   = EXCEPT [ expression [ AS NAME ] ] ":" block ;
with_stmt       = WITH expression [ AS target ] ":" block ;
funcdef         = DEF NAME "(" [ params ] ")" [ "->" type_expr ] ":" block ;
params          = param { "," param } [ "," ] ;
param           = NAME [ ":" type_expr ] [ "=" expression ] ;
classdef        = CLASS NAME [ "(" expression ")" ] ":" block ;

block           = NEWLINE INDENT statement { statement } DEDENT
                | simple_stmts ;

type_expr       = expression ;     (* parsed and stored; not checked in v0.1 *)

(* ---- expressions, lowest to highest precedence ---- *)
expression_list = expression { "," expression } [ "," ] ;
expression      = lambda_expr | conditional ;
lambda_expr     = LAMBDA [ params ] ":" expression ;
conditional     = or_expr [ IF or_expr ELSE expression ] ;   (* a ਜੇ c ਨਹੀਂ ਤਾਂ b *)
or_expr         = and_expr { OR and_expr } ;
and_expr        = not_expr { AND not_expr } ;
not_expr        = NOT not_expr | comparison ;
comparison      = bit_or { comp_op bit_or } ;
comp_op         = "==" | "!=" | "<" | ">" | "<=" | ">="
                | IN | NOT_IN | IS | IS_NOT ;
bit_or          = bit_xor { "|" bit_xor } ;
bit_xor         = bit_and { "^" bit_and } ;
bit_and         = shift { "&" shift } ;
shift           = sum { ( "<<" | ">>" ) sum } ;
sum             = term { ( "+" | "-" ) term } ;
term            = factor { ( "*" | "/" | "//" | "%" ) factor } ;
factor          = ( "+" | "-" | "~" ) factor | power ;
power           = primary [ "**" factor ] ;
primary         = atom { "." NAME | "(" [ arguments ] ")" | "[" subscript "]" } ;
arguments       = argument { "," argument } [ "," ] ;
argument        = expression | NAME "=" expression ;   (* positional args first *)
subscript       = expression | [ expression ] ":" [ expression ] [ ":" [ expression ] ] ;
atom            = NAME | NUMBER | STRING { STRING } | TRUE | FALSE | NONE
                | "(" [ expression_list ] ")"
                | "[" [ expression_list ] "]"
                | "{" [ dict_items | expression_list ] "}" ;
dict_items      = expression ":" expression { "," expression ":" expression } [ "," ] ;
```

Notes
- Comparisons chain like Python: `੦ < x < ੧੦` means `੦ < x ਅਤੇ x < ੧੦`.
- `{}` is an empty ਕੋਸ਼ (dict); an empty ਸਮੂਹ (set) is `ਸਮੂਹ()`.
- `ਮੋੜੋ` outside a function is `E0105`; `ਰੁਕੋ` / `ਅੱਗੇ` outside a loop is `E0106`.
  These are compile-time errors, reported before the program runs.
- `ਨਹੀਂ ਤਾਂ ਜੇ` is read as elif only when `ਜੇ` follows `ਨਹੀਂ ਤਾਂ` on the same line.

---

## 5. Semantics

### 5.1 Values and types
| Type | Name | Notes |
|---|---|---|
| None | `ਖਾਲੀ` | single value |
| bool | `ਤਰਕ` | `ਸੱਚ`, `ਝੂਠ`. **🔎 REVIEW:** unlike Python, ਤਰਕ is *not* a number type: `ਸੱਚ + ੧` is a ਕਿਸਮ_ਗਲਤੀ (TypeError). |
| int | `ਪੂਰਨ` | arbitrary precision |
| float | `ਦਸ਼ਮਲਵ` | IEEE-754 64-bit |
| str | `ਲਿਖਤ` | immutable; see §5.3 |
| list | `ਸੂਚੀ` | mutable sequence |
| tuple | `ਜੁੱਟ` | immutable sequence |
| dict | `ਕੋਸ਼` | insertion-ordered |
| set | `ਸਮੂਹ` | unordered, unique values |
| function, class, instance, module, exception | | |

### 5.2 Truthiness
False values: `ਝੂਠ`, `ਖਾਲੀ`, `੦`, `੦.੦`, empty ਲਿਖਤ / ਸੂਚੀ / ਜੁੱਟ / ਕੋਸ਼ / ਸਮੂਹ.
Everything else is true, the same as Python.

### 5.3 Text
- All ਲਿਖਤ values are stored **NFC-normalized**. Text from literals, `ਪੁੱਛੋ`, files
  and concatenation is normalized on creation, so two strings that look the same
  always compare equal. **🔎 REVIEW**
- **Length, indexing, slicing and iteration work on grapheme clusters**
  (extended grapheme clusters, Unicode UAX #29), not code points.
  `ਲੰਬਾਈ("ਪੰਜਾਬ")` counts what a reader sees (ਪੰ · ਜਾ · ਬ). **🔎 REVIEW:**
  this is the biggest deliberate difference from Python. Indexing is O(n);
  the implementation may cache grapheme boundaries.
- The conformance suite must pin exact results for tricky words, including
  conjuncts (`ਪ੍ਰ`, `ਸ਼੍ਰੇ`), addak (`ਸੱਪ`) and tippi/bindi (`ਪੰਜ`, `ਨਹੀਂ`).
- Ordering comparison (`<`) is by code point of the NFC form. Punjabi
  dictionary order (collation) is a library feature for later.

### 5.4 Numbers
- `/` always gives a ਦਸ਼ਮਲਵ (float). `//` is floor division. `%` takes the sign of
  the divisor (Python behaviour). `**` with a negative ਪੂਰਨ exponent gives a ਦਸ਼ਮਲਵ.
- Division or modulo by zero raises `ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ`.
- Mixed ਪੂਰਨ/ਦਸ਼ਮਲਵ arithmetic gives a ਦਸ਼ਮਲਵ.
- `ਲਿਖੋ` prints numbers with ASCII digits by default. **🔎 REVIEW:** a run option
  `--ਗੁਰਮੁਖੀ-ਅੰਕ` (or a setting) to print Gurmukhi digits.

### 5.5 Equality and identity
- `==` compares by value for built-in types. For class instances it is identity
  unless the class defines an equality special method (v0.2).
- `ਹੈ` / `ਹੈ ਨਹੀਂ` test identity (is / is not).

### 5.6 Names and scopes
- Scopes follow Python's LEGB rule (local, enclosing, global, built-in).
- Assignment inside a function creates a local name unless the name is declared
  `ਸਾਂਝਾ` (global) or `ਬਾਹਰਲਾ` (nonlocal).
- Using a name that is not defined raises `ਨਾਮ_ਗਲਤੀ`.

### 5.7 Functions
- Functions are first-class values and form closures.
- Calls bind positional arguments first, then keyword arguments. A wrong number
  of arguments raises `ਕਿਸਮ_ਗਲਤੀ`.
- **Default values are evaluated at every call**, not once when the function is
  defined. This removes Python's shared-mutable-default bug
  (`ਕਾਰਜ f(x=[])`). **🔎 REVIEW**
- A function without `ਮੋੜੋ` returns `ਖਾਲੀ`.
- Reaching the maximum call depth raises `ਦੁਹਰਾਓ_ਗਲਤੀ`. The limit is 1000
  for the native CLI and 256 for the WebAssembly playground.

### 5.8 Classes
- Single inheritance in v0.1: `ਸ਼੍ਰੇਣੀ ਕੁੱਤਾ(ਜਾਨਵਰ):`.
- Methods receive the instance as the first parameter, by convention named `ਆਪ`.
- The constructor is `__ਸ਼ੁਰੂ__`; conversion to text uses `__ਲਿਖਤ__`. **🔎 REVIEW** names.
- `ਮੂਲ()` (super) inside a method returns a proxy to the parent class.
- Reading a missing attribute raises `ਗੁਣ_ਗਲਤੀ`.

### 5.9 Exceptions
- `ਸੁੱਟੋ X` accepts an exception class (instantiated with no arguments) or an instance.
- `ਫੜੋ E ਵਜੋਂ ਗ:` matches when the raised exception is an instance of E or a subclass.
  A bare `ਫੜੋ:` catches everything.
- `ਅਖੀਰ` always runs, including after `ਮੋੜੋ`, `ਰੁਕੋ` and `ਅੱਗੇ`.
- User exceptions are classes inheriting from `ਗਲਤੀ`. The hierarchy is in `keywords.toml`.

### 5.10 Iteration
`ਹਰ x ਵਿੱਚ y` works for ਸੂਚੀ, ਜੁੱਟ, ਲਿਖਤ (grapheme clusters), ਕੋਸ਼ (keys),
ਸਮੂਹ and ਲੜੀ(…). A user-defined iterator protocol comes in v0.2.

### 5.11 Modules
- Each `.sapp` file is a module. `ਲਿਆਓ ਨਾਮ` loads `ਨਾਮ.sapp`, searching in order:
  the importing file's folder, the folders in `SAPP_PATH`, then the standard library.
- A module runs once; later imports reuse it. Circular imports are allowed if
  they don't use names before definition.
- A missing module raises `ਲਿਆਓ_ਗਲਤੀ`.
- Standard library in v0.1: `ਗਣਿਤ` (math). More modules come in phase 4.

### 5.12 `ਨਾਲ` (with)
`ਨਾਲ ਪ੍ਰਬੰਧਕ ਵਜੋਂ ਨ:` evaluates `ਪ੍ਰਬੰਧਕ`, calls its `__ਦਾਖਲ__()` and binds the
result to `ਨ`. When the block ends — normally, through `ਮੋੜੋ`/`ਰੁਕੋ`/`ਅੱਗੇ`, or by
an exception — it calls `__ਨਿਕਾਸ__(ਗਲਤੀ)`, where `ਗਲਤੀ` is the exception or
`ਖਾਲੀ`. If `__ਨਿਕਾਸ__` returns a true value the exception is suppressed.
Files opened with `ਖੋਲ੍ਹੋ` close themselves at the end of the block.
**🔎 REVIEW:** the names `__ਦਾਖਲ__` / `__ਨਿਕਾਸ__`, and the single-argument exit
(Python passes three).

### 5.13 Type hints
Annotations (`x: ਪੂਰਨ`, `-> ਲਿਖਤ`) are parsed, kept in the syntax tree and
ignored at run time. A separate checker (`sapp jaanch`) is planned after v1.0.

---

## 6. Built-ins (v0.1)

| Sapp | Behaviour |
|---|---|
| `ਲਿਖੋ(*ਮੁੱਲ, ਵਿਚਕਾਰ=" ", ਅੰਤ="\n")` | print values |
| `ਪੁੱਛੋ(ਸਵਾਲ="")` | read a line from input, returns ਲਿਖਤ |
| `ਲੰਬਾਈ(x)` | length (graphemes for ਲਿਖਤ) |
| `ਲੜੀ(ਅੰਤ)`, `ਲੜੀ(ਸ਼ੁਰੂ, ਅੰਤ, ਕਦਮ=੧)` | range |
| `ਕਿਸਮ(x)` | type of x |
| `ਕਿਸਮ_ਹੈ(x, T)` | isinstance |
| `ਜੋੜ`, `ਘੱਟੋ_ਘੱਟ`, `ਵੱਧੋ_ਵੱਧ`, `ਤਰਤੀਬ`, `ਗੋਲ` | sum, min, max, sorted, round |
| `ਨੰਬਰਵਾਰ`, `ਜੋੜੀਆਂ` | enumerate, zip |
| `ਖੋਲ੍ਹੋ` | open a file (phase 4) |
| `ਮੂਲ()` | super |
| `ਪੂਰਨ ਦਸ਼ਮਲਵ ਲਿਖਤ ਤਰਕ ਸੂਚੀ ਜੁੱਟ ਕੋਸ਼ ਸਮੂਹ` | type constructors / conversions |

Methods on built-in types (for example `ਸੂਚੀ.ਜੋੜੋ` for append) are listed in a
separate document, `docs/builtins.md`, written during phase 2. **🔎 REVIEW** each name.

---

## 7. Diagnostics

### 7.1 Format
```
ਗਲਤੀ[E0101]: ਇੱਥੇ ':' ਦੀ ਉਮੀਦ ਸੀ
  --> ਉਦਾਹਰਨ.sapp:3:15
   |
 3 | ਜੇ ਗਿਣਤੀ > ੫
   |               ^ ਇੱਥੇ ':' ਲਗਾਓ
```
- The message is in Punjabi. The `-->` location uses ASCII digits so that editors
  and CI tools can parse it.
- Columns count grapheme clusters, so the `^` lines up under what the user sees.
- Every diagnostic has a stable code. English glosses live in
  `docs/errors.md` (generated from the catalogue).

### 7.2 Runtime errors
An uncaught exception prints the call chain, most recent last:
```
ਪਿੱਛਾ (ਸਭ ਤੋਂ ਤਾਜ਼ਾ ਆਖਰ ਵਿੱਚ):
  ਫ਼ਾਈਲ ਉਦਾਹਰਨ.sapp, ਲਾਈਨ 9, ਕਾਰਜ ਭਾਗ ਵਿੱਚ
ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ: ਸਿਫ਼ਰ ਨਾਲ ਭਾਗ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ
```
Exit code: `0` success, `1` uncaught runtime error, `2` compile-time (lex/parse) error.

### 7.3 Initial catalogue (🔎 REVIEW the Punjabi wording)

The complete, current list (including codes added during implementation) is
`docs/errors.md`, generated from `crates/sapp_diag`.


| Code | Punjabi message | English gloss |
|---|---|---|
| E0001 | ਅਣਪਛਾਤਾ ਅੱਖਰ '{c}' | unknown character |
| E0002 | ਲਿਖਤ ਬੰਦ ਨਹੀਂ ਹੋਈ — ਆਖਰੀ {q} ਗਾਇਬ ਹੈ | unterminated string |
| E0003 | ਹਾਸ਼ੀਏ ਵਿੱਚ ਟੈਬ ਦੀ ਇਜਾਜ਼ਤ ਨਹੀਂ, ਖਾਲੀ ਥਾਂਵਾਂ ਵਰਤੋ | tab in indentation |
| E0004 | ਹਾਸ਼ੀਆ ਕਿਸੇ ਪਿਛਲੇ ਪੱਧਰ ਨਾਲ ਮੇਲ ਨਹੀਂ ਖਾਂਦਾ | inconsistent dedent |
| E0005 | ਇੱਕ ਗਿਣਤੀ ਵਿੱਚ ਗੁਰਮੁਖੀ ਅਤੇ ਅੰਗਰੇਜ਼ੀ ਅੰਕ ਨਹੀਂ ਮਿਲਾ ਸਕਦੇ | mixed digit systems |
| E0006 | '{w}' ਇਕੱਲਾ ਨਹੀਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ; ਕੀ ਤੁਹਾਡਾ ਮਤਲਬ '{phrase}' ਸੀ? | lone phrase component |
| E0007 | ਫ਼ਾਈਲ ਸਹੀ UTF-8 ਨਹੀਂ ਹੈ | invalid UTF-8 |
| E0008 | ਨਾਮ ਵਿੱਚ ਅਦਿੱਖ ਜੋੜਨ ਵਾਲਾ ਅੱਖਰ ਹੈ | ZWJ/ZWNJ in identifier |
| E0009 | ਗਿਣਤੀ ਸਿਫ਼ਰ ਨਾਲ ਸ਼ੁਰੂ ਨਹੀਂ ਹੋ ਸਕਦੀ | leading zero |
| E0010 | ਅਣਜਾਣ ਬਚਾਓ-ਕ੍ਰਮ '\{c}' | unknown escape |
| E0101 | ਇੱਥੇ '{tok}' ਦੀ ਉਮੀਦ ਨਹੀਂ ਸੀ | unexpected token |
| E0102 | ਇੱਥੇ '{x}' ਦੀ ਉਮੀਦ ਸੀ | expected X |
| E0104 | ਇੱਥੇ ਅੰਦਰ ਵੱਲ ਹਾਸ਼ੀਏ ਵਾਲਾ ਬਲਾਕ ਚਾਹੀਦਾ ਹੈ | expected indented block |
| E0105 | '{kw}' ਸਿਰਫ਼ ਕਾਰਜ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ | return outside function |
| E0106 | '{kw}' ਸਿਰਫ਼ ਚੱਕਰ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ | break/continue outside loop |
| E0107 | '{w}' ਰਾਖਵਾਂ ਸ਼ਬਦ ਹੈ, ਇਸਨੂੰ ਨਾਮ ਵਜੋਂ ਨਹੀਂ ਵਰਤ ਸਕਦੇ | keyword used as a name |
| E0108 | ਇਸ ਨੂੰ ਮੁੱਲ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ | invalid assignment target |
| E0109 | ਬੰਦ ਕਰਨ ਵਾਲੀ '{b}' ਗਾਇਬ ਹੈ | unclosed bracket |
| E0110 | '{feature}' ਹਾਲੇ ਉਪਲਬਧ ਨਹੀਂ ਹੈ | feature not available yet |
| E0111 | ਬਣਤਰ ਬਹੁਤ ਡੂੰਘੀ ਹੈ | nesting too deep (added in implementation, 🔎 REVIEW) |
| E0301 | '{file}' ਫ਼ਾਈਲ ਪੜ੍ਹੀ ਨਹੀਂ ਜਾ ਸਕੀ | cannot read file (command line, 🔎 REVIEW) |
| E0302 | ਅਣਜਾਣ ਹੁਕਮ '{cmd}'; 'sapp ਮਦਦ' ਵੇਖੋ | unknown command (command line, 🔎 REVIEW) |
| R0201 | '{name}' ਨਾਮ ਨਹੀਂ ਮਿਲਿਆ | name not found (ਨਾਮ_ਗਲਤੀ) |
| R0202 | ਸਿਫ਼ਰ ਨਾਲ ਭਾਗ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ | division by zero |
| R0203 | '{op}' {a} ਅਤੇ {b} ਵਿਚਕਾਰ ਨਹੀਂ ਚੱਲ ਸਕਦਾ | unsupported operand types |
| R0204 | ਸੂਚਕ {i} ਸੀਮਾ ਤੋਂ ਬਾਹਰ ਹੈ | index out of range |
| R0205 | ਕੁੰਜੀ {k} ਨਹੀਂ ਮਿਲੀ | key not found |
| R0206 | {type} ਕੋਲ '{attr}' ਗੁਣ ਨਹੀਂ ਹੈ | missing attribute |
| R0207 | '{f}' ਨੂੰ {n} ਮੁੱਲ ਚਾਹੀਦੇ ਸਨ, {m} ਮਿਲੇ | wrong argument count |
| R0208 | ਕਾਰਜ ਬਹੁਤ ਡੂੰਘਾਈ ਤੱਕ ਆਪਣੇ ਆਪ ਨੂੰ ਬੁਲਾ ਰਿਹਾ ਹੈ | recursion too deep |
| R0209 | {type} ਉੱਤੇ ਚੱਕਰ ਨਹੀਂ ਚਲਾਇਆ ਜਾ ਸਕਦਾ | not iterable |
| R0210 | '{text}' ਨੂੰ ਗਿਣਤੀ ਵਿੱਚ ਨਹੀਂ ਬਦਲਿਆ ਜਾ ਸਕਦਾ | invalid number conversion |

---

## 8. Not in v0.1 (planned)

| Feature | Target |
|---|---|
| List/dict/set comprehensions (`[x*x ਹਰ x ਵਿੱਚ ਸੂਚੀ]`) | v0.2 |
| Formatted text (f-strings) | v0.2 |
| `*args`, `**kwargs`, unpacking in calls | v0.2 |
| Operator overloading via special methods | v0.2 |
| User-defined iterators, `ਦਿਓ` (yield) | v0.2 |
| Multiple inheritance | v0.3 |
| `ਮਿਲਾਓ` / `ਹਾਲਤ` (match/case) | v0.3 |
| `ਉਡੀਕੋ` / async | v1.x |
| Static type checker | after v1.0 |
| C FFI, package manager | after v1.0 |
| Shahmukhi script | after v1.0 |
| `while … else`, `for … else` | not planned (confusing in Python too) |

---

## 9. Open questions

1. Punjabi names for methods on built-in types (append, keys, split, …).
2. Formatted-text syntax for v0.2.
3. Gurmukhi digits in output: default or opt-in?
4. Collation (Punjabi dictionary order) in the standard library.
5. ~~License for the project~~ — decided: MIT OR Apache-2.0.

---

## Appendix A — Example

```sapp
ਗਣਿਤ ਤੋਂ ਲਿਆਓ ਜੜ੍ਹ

ਸ਼੍ਰੇਣੀ ਗੋਲਾ:
    ਕਾਰਜ __ਸ਼ੁਰੂ__(ਆਪ, ਅਰਧਵਿਆਸ: ਦਸ਼ਮਲਵ):
        ਆਪ.ਅਰਧਵਿਆਸ = ਅਰਧਵਿਆਸ

    ਕਾਰਜ ਖੇਤਰ(ਆਪ) -> ਦਸ਼ਮਲਵ:
        ਮੋੜੋ ੩.੧੪੧੬ * ਆਪ.ਅਰਧਵਿਆਸ ** ੨

ਕਾਰਜ ਜਾਂਚ(ਗਿਣਤੀ: ਪੂਰਨ) -> ਲਿਖਤ:
    ਜੇ ਗਿਣਤੀ % ੨ == ੦:
        ਮੋੜੋ "ਜਿਸਤ"
    ਨਹੀਂ ਤਾਂ:
        ਮੋੜੋ "ਟਾਂਕ"

ਹਰ ਨ ਵਿੱਚ ਲੜੀ(੫):
    ਲਿਖੋ(ਨ, ਜਾਂਚ(ਨ))

ਕੋਸ਼ਿਸ਼:
    ਲਿਖੋ(੧੦ / ੦)
ਫੜੋ ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ ਵਜੋਂ ਗ:
    ਲਿਖੋ("ਗਲਤੀ:", ਗ)
ਅਖੀਰ:
    ਲਿਖੋ(ਗੋਲਾ(੨.੦).ਖੇਤਰ())
```
