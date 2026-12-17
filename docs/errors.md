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
| R0211 | {type} ਨੂੰ ਕੁੰਜੀ ਵਜੋਂ ਨਹੀਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ | {type} cannot be used as a key (unhashable) |
| R0212 | {type} ਨੂੰ ਬੁਲਾਇਆ ਨਹੀਂ ਜਾ ਸਕਦਾ | {type} is not callable |
| R0213 | '{op}' {a} ਉੱਤੇ ਨਹੀਂ ਚੱਲ ਸਕਦਾ | '{op}' is not supported for {a} |
| R0214 | {type} ਦਾ ਸੂਚਕ {i} ਨਹੀਂ ਹੋ ਸਕਦਾ | {i} cannot index a {type} |
| R0215 | {n} ਮੁੱਲ ਚਾਹੀਦੇ ਸਨ, {m} ਮਿਲੇ | expected {n} values to unpack, got {m} |
| R0216 | ਯਕੀਨੀ ਬਣਾਈ ਸ਼ਰਤ ਸੱਚ ਨਹੀਂ ਨਿਕਲੀ | assertion failed |
| R0217 | '{f}' ਨੂੰ '{name}' ਨਾਮ ਦਾ ਮੁੱਲ ਨਹੀਂ ਚਾਹੀਦਾ | '{f}' got an unexpected keyword argument '{name}' |
| R0218 | '{f}' ਨੂੰ '{name}' ਦੋ ਵਾਰ ਮਿਲਿਆ | '{f}' got multiple values for '{name}' |
| R0219 | ਸਿਰਫ਼ ਗਲਤੀਆਂ ਸੁੱਟੀਆਂ ਜਾਂ ਫੜੀਆਂ ਜਾ ਸਕਦੀਆਂ ਹਨ, {type} ਨਹੀਂ | only exceptions can be raised or caught, not {type} |
| R0220 | ਦੁਬਾਰਾ ਸੁੱਟਣ ਲਈ ਕੋਈ ਗਲਤੀ ਨਹੀਂ ਹੈ | no active exception to re-raise |
| R0221 | ਕਦਮ ਸਿਫ਼ਰ ਨਹੀਂ ਹੋ ਸਕਦਾ | step cannot be zero |
| R0222 | '{f}' ਨੂੰ ਖਾਲੀ ਲੜੀ ਮਿਲੀ | '{f}' got an empty sequence |
| R0223 | ਮਾਪੇ ਵਜੋਂ ਸ਼੍ਰੇਣੀ ਚਾਹੀਦੀ ਹੈ, {type} ਮਿਲਿਆ | the parent must be a class, not {type} |
| R0224 | '{f}' ਸਿਰਫ਼ ਸ਼੍ਰੇਣੀ ਦੇ ਢੰਗ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ | '{f}' can only be used inside a method |
| R0225 | {type} ਨੂੰ {target} ਵਿੱਚ ਨਹੀਂ ਬਦਲਿਆ ਜਾ ਸਕਦਾ | {type} cannot be converted to {target} |
| R0226 | ਗਿਣਤੀ ਬਹੁਤ ਵੱਡੀ ਹੈ | number too large |
| R0227 | {type} ਦੇ ਗੁਣ ਬਦਲੇ ਨਹੀਂ ਜਾ ਸਕਦੇ | attributes of {type} cannot be set |
| R0228 | {type} ਵਿੱਚ ਮੁੱਲ ਬਦਲੇ ਨਹੀਂ ਜਾ ਸਕਦੇ | {type} does not support item assignment |
| R0229 | {v} ਨਹੀਂ ਮਿਲਿਆ | {v} not found |
| R0230 | ਖਾਲੀ {type} ਵਿੱਚੋਂ ਕੁਝ ਨਹੀਂ ਕੱਢਿਆ ਜਾ ਸਕਦਾ | cannot pop from an empty {type} |
| R0231 | ਨਕਾਰਾਤਮਕ ਖਿਸਕਾਅ | negative shift count |
| R0232 | '{f}' ਲਈ ਇਹ ਮੁੱਲ ਸੀਮਾ ਤੋਂ ਬਾਹਰ ਹੈ | math domain error in '{f}' |
| R0233 | '{f}' ਨੂੰ {expected} ਚਾਹੀਦਾ ਸੀ, {type} ਮਿਲਿਆ | '{f}' expected {expected}, got {type} |
| R0234 | '{name}' ਮੋਡੀਊਲ ਨਹੀਂ ਮਿਲਿਆ | module '{name}' not found |
| R0235 | '{module}' ਵਿੱਚ '{name}' ਨਹੀਂ ਹੈ | cannot import '{name}' from '{module}' |
| R0236 | '{path}' ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਿਆ: {reason} | file operation on '{path}' failed: {reason} |
| R0237 | ਹੋਰ ਇਨਪੁੱਟ ਨਹੀਂ ਹੈ | no more input (end of file) |
| R0238 | ਬੰਦ ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਦਾ | operation on a closed file |
| R0239 | ਅਣਜਾਣ ਫ਼ਾਈਲ ਢੰਗ '{mode}' | unknown file mode '{mode}' |
| R0240 | '{name}' ਹਾਲੇ ਲੋਡ ਹੋ ਰਿਹਾ ਹੈ | module '{name}' is still being loaded |

## Hints

Short notes printed under the `^` marker.

| Hint | Punjabi | English |
|---|---|---|
| `insert_here` | ਇੱਥੇ '{x}' ਲਗਾਓ | put '{x}' here |
| `opened_here` | '{b}' ਇੱਥੇ ਖੁੱਲ੍ਹੀ ਸੀ | '{b}' was opened here |
