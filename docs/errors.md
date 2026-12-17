# Sapp diagnostics

<!-- Generated from crates/sapp_diag/src/catalogue.rs. Do not edit by hand.
     Regenerate with: SAPP_BLESS=1 cargo test -p sapp_diag -->

Codes `E0xxx` are compile-time errors (exit code 2), `R0xxx` are run-time
errors (exit code 1). Placeholders in braces are filled in per message.

| Code | Punjabi | English |
|---|---|---|
| E0001 | ਅਣਪਛਾਤਾ ਅੱਖਰ '{c}' | unknown character '{c}' |
| E0002 | ਲਿਖਤ ਬੰਦ ਨਹੀਂ ਹੋਈ — ਆਖਰੀ {q} ਗਾਇਬ ਹੈ | unterminated string — the closing {q} is missing |
| E0003 | ਹਾਸ਼ੀਏ ਵਿੱਚ ਟੈਬ ਦੀ ਇਜਾਜ਼ਤ ਨਹੀਂ, ਖਾਲੀ ਥਾਂਵਾਂ ਵਰਤੋ | tab in indentation; use spaces |
| E0004 | ਹਾਸ਼ੀਆ ਕਿਸੇ ਪਿਛਲੇ ਪੱਧਰ ਨਾਲ ਮੇਲ ਨਹੀਂ ਖਾਂਦਾ | dedent does not match any outer indentation level |
| E0005 | ਇੱਕ ਗਿਣਤੀ ਵਿੱਚ ਗੁਰਮੁਖੀ ਅਤੇ ਅੰਗਰੇਜ਼ੀ ਅੰਕ ਨਹੀਂ ਮਿਲਾ ਸਕਦੇ | a number cannot mix Gurmukhi and ASCII digits |
| E0006 | '{w}' ਇਕੱਲਾ ਨਹੀਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ; ਕੀ ਤੁਹਾਡਾ ਮਤਲਬ '{phrase}' ਸੀ? | '{w}' cannot be used alone; did you mean '{phrase}'? |
| E0007 | ਫ਼ਾਈਲ ਸਹੀ UTF-8 ਨਹੀਂ ਹੈ | the file is not valid UTF-8 |
| E0008 | ਨਾਮ ਵਿੱਚ ਅਦਿੱਖ ਜੋੜਨ ਵਾਲਾ ਅੱਖਰ ਹੈ | invisible joiner (ZWJ/ZWNJ) in a name |
| E0009 | ਗਿਣਤੀ ਸਿਫ਼ਰ ਨਾਲ ਸ਼ੁਰੂ ਨਹੀਂ ਹੋ ਸਕਦੀ | a number cannot start with zero |
| E0010 | ਅਣਜਾਣ ਬਚਾਓ-ਕ੍ਰਮ '\\{c}' | unknown escape sequence '\\{c}' |
| E0101 | ਇੱਥੇ '{tok}' ਦੀ ਉਮੀਦ ਨਹੀਂ ਸੀ | unexpected '{tok}' here |
| E0102 | ਇੱਥੇ '{x}' ਦੀ ਉਮੀਦ ਸੀ | expected '{x}' here |
| E0104 | ਇੱਥੇ ਅੰਦਰ ਵੱਲ ਹਾਸ਼ੀਏ ਵਾਲਾ ਬਲਾਕ ਚਾਹੀਦਾ ਹੈ | expected an indented block here |
| E0105 | '{kw}' ਸਿਰਫ਼ ਕਾਰਜ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ | '{kw}' (return) can only be used inside a function |
| E0106 | '{kw}' ਸਿਰਫ਼ ਚੱਕਰ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ | '{kw}' (break/continue) can only be used inside a loop |
| E0107 | '{w}' ਰਾਖਵਾਂ ਸ਼ਬਦ ਹੈ, ਇਸਨੂੰ ਨਾਮ ਵਜੋਂ ਨਹੀਂ ਵਰਤ ਸਕਦੇ | '{w}' is a reserved word and cannot be used as a name |
| E0108 | ਇਸ ਨੂੰ ਮੁੱਲ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ | cannot assign to this |
| E0109 | ਬੰਦ ਕਰਨ ਵਾਲੀ '{b}' ਗਾਇਬ ਹੈ | the closing '{b}' is missing |
| E0110 | '{feature}' ਹਾਲੇ ਉਪਲਬਧ ਨਹੀਂ ਹੈ | '{feature}' is not available yet |
| E0111 | ਬਣਤਰ ਬਹੁਤ ਡੂੰਘੀ ਹੈ | code is nested too deeply |
| E0301 | '{file}' ਫ਼ਾਈਲ ਪੜ੍ਹੀ ਨਹੀਂ ਜਾ ਸਕੀ | cannot read file '{file}' |
| E0302 | ਅਣਜਾਣ ਹੁਕਮ '{cmd}'; 'sapp ਮਦਦ' ਵੇਖੋ | unknown command '{cmd}'; see 'sapp help' |
| R0201 | '{name}' ਨਾਮ ਨਹੀਂ ਮਿਲਿਆ | name '{name}' not found |
| R0202 | ਸਿਫ਼ਰ ਨਾਲ ਭਾਗ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ | division by zero |
| R0203 | '{op}' {a} ਅਤੇ {b} ਵਿਚਕਾਰ ਨਹੀਂ ਚੱਲ ਸਕਦਾ | '{op}' is not supported between {a} and {b} |
| R0204 | ਸੂਚਕ {i} ਸੀਮਾ ਤੋਂ ਬਾਹਰ ਹੈ | index {i} out of range |
| R0205 | ਕੁੰਜੀ {k} ਨਹੀਂ ਮਿਲੀ | key {k} not found |
| R0206 | {type} ਕੋਲ '{attr}' ਗੁਣ ਨਹੀਂ ਹੈ | {type} has no attribute '{attr}' |
| R0207 | '{f}' ਨੂੰ {n} ਮੁੱਲ ਚਾਹੀਦੇ ਸਨ, {m} ਮਿਲੇ | '{f}' takes {n} arguments, got {m} |
| R0208 | ਕਾਰਜ ਬਹੁਤ ਡੂੰਘਾਈ ਤੱਕ ਆਪਣੇ ਆਪ ਨੂੰ ਬੁਲਾ ਰਿਹਾ ਹੈ | recursion too deep |
| R0209 | {type} ਉੱਤੇ ਚੱਕਰ ਨਹੀਂ ਚਲਾਇਆ ਜਾ ਸਕਦਾ | {type} is not iterable |
| R0210 | '{text}' ਨੂੰ ਗਿਣਤੀ ਵਿੱਚ ਨਹੀਂ ਬਦਲਿਆ ਜਾ ਸਕਦਾ | '{text}' cannot be converted to a number |

## Hints

Short notes printed under the `^` marker.

| Hint | Punjabi | English |
|---|---|---|
| `insert_here` | ਇੱਥੇ '{x}' ਲਗਾਓ | put '{x}' here |
| `opened_here` | '{b}' ਇੱਥੇ ਖੁੱਲ੍ਹੀ ਸੀ | '{b}' was opened here |
