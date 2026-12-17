# Sapp built-ins

<!-- Generated from keywords.toml. Do not edit by hand.
     Regenerate with: SAPP_BLESS=1 cargo test -p sapp_eval -->

🔎 marks names that still need the maintainer's review. All names are
matched with nukta folding (DECISIONS D007).

## Functions

| Sapp | id |
|---|---|
| `ਲਿਖੋ` | print |
| `ਪੁੱਛੋ` | input |
| `ਲੰਬਾਈ` | len |
| `ਲੜੀ` | range |
| `ਕਿਸਮ` | type |
| `ਜੋੜ` | sum |
| `ਘੱਟੋ_ਘੱਟ` | min |
| `ਵੱਧੋ_ਵੱਧ` | max |
| `ਤਰਤੀਬ` | sorted |
| `ਖੋਲ੍ਹੋ` | open |
| `ਮੂਲ` 🔎 | super |
| `ਕਿਸਮ_ਹੈ` 🔎 | isinstance |
| `ਨੰਬਰਵਾਰ` 🔎 | enumerate |
| `ਜੋੜੀਆਂ` 🔎 | zip |
| `ਗੋਲ` 🔎 | round |

### Keyword arguments

| Function | Argument |
|---|---|
| `ਲਿਖੋ` | `ਵਿਚਕਾਰ` |
| `ਲਿਖੋ` | `ਅੰਤ` |
| `ਪੁੱਛੋ` | `ਸਵਾਲ` |
| `ਲੜੀ` | `ਸ਼ੁਰੂ` |
| `ਲੜੀ` | `ਅੰਤ` |
| `ਲੜੀ` | `ਕਦਮ` |
| `ਨੰਬਰਵਾਰ` | `ਸ਼ੁਰੂ` 🔎 |
| `ਜੋੜ` | `ਸ਼ੁਰੂ` 🔎 |
| `ਖੋਲ੍ਹੋ` | `ਢੰਗ` 🔎 |

## Types

| Sapp | id |
|---|---|
| `ਪੂਰਨ` | int |
| `ਦਸ਼ਮਲਵ` | float |
| `ਲਿਖਤ` | str |
| `ਤਰਕ` | bool |
| `ਸੂਚੀ` | list |
| `ਕੋਸ਼` | dict |
| `ਸਮੂਹ` | set |
| `ਜੁੱਟ` | tuple |

## Methods of built-in types

| Type | Method | id |
|---|---|---|
| `ਸੂਚੀ` | `ਜੋੜੋ` 🔎 | append |
| `ਸੂਚੀ` | `ਕੱਢੋ` 🔎 | pop |
| `ਸੂਚੀ` | `ਪਾਓ` 🔎 | insert |
| `ਸੂਚੀ` | `ਹਟਾਓ` 🔎 | remove |
| `ਸੂਚੀ` | `ਵਧਾਓ` 🔎 | extend |
| `ਸੂਚੀ` | `ਥਾਂ` 🔎 | index |
| `ਸੂਚੀ` | `ਗਿਣੋ` 🔎 | count |
| `ਸੂਚੀ` | `ਛਾਂਟੋ` 🔎 | sort |
| `ਸੂਚੀ` | `ਉਲਟਾਓ` 🔎 | reverse |
| `ਸੂਚੀ` | `ਸਾਫ਼_ਕਰੋ` 🔎 | clear |
| `ਸੂਚੀ` | `ਨਕਲ` 🔎 | copy |
| `ਜੁੱਟ` | `ਥਾਂ` 🔎 | index |
| `ਜੁੱਟ` | `ਗਿਣੋ` 🔎 | count |
| `ਕੋਸ਼` | `ਕੁੰਜੀਆਂ` 🔎 | keys |
| `ਕੋਸ਼` | `ਮੁੱਲ` 🔎 | values |
| `ਕੋਸ਼` | `ਜੋੜੇ` 🔎 | items |
| `ਕੋਸ਼` | `ਲਵੋ` 🔎 | get |
| `ਕੋਸ਼` | `ਕੱਢੋ` 🔎 | pop |
| `ਕੋਸ਼` | `ਨਵਿਆਓ` 🔎 | update |
| `ਕੋਸ਼` | `ਸਾਫ਼_ਕਰੋ` 🔎 | clear |
| `ਕੋਸ਼` | `ਨਕਲ` 🔎 | copy |
| `ਸਮੂਹ` | `ਪਾਓ` 🔎 | add |
| `ਸਮੂਹ` | `ਹਟਾਓ` 🔎 | remove |
| `ਸਮੂਹ` | `ਤਿਆਗੋ` 🔎 | discard |
| `ਸਮੂਹ` | `ਸੰਘ` 🔎 | union |
| `ਸਮੂਹ` | `ਸਾਂਝ` 🔎 | intersection |
| `ਸਮੂਹ` | `ਫ਼ਰਕ` 🔎 | difference |
| `ਸਮੂਹ` | `ਸਾਫ਼_ਕਰੋ` 🔎 | clear |
| `ਸਮੂਹ` | `ਨਕਲ` 🔎 | copy |
| `ਲਿਖਤ` | `ਵੱਡੇ_ਅੱਖਰ` 🔎 | upper |
| `ਲਿਖਤ` | `ਛੋਟੇ_ਅੱਖਰ` 🔎 | lower |
| `ਲਿਖਤ` | `ਛਾਂਗੋ` 🔎 | strip |
| `ਲਿਖਤ` | `ਵੰਡੋ` 🔎 | split |
| `ਲਿਖਤ` | `ਪਰੋਵੋ` 🔎 | join |
| `ਲਿਖਤ` | `ਬਦਲੋ` 🔎 | replace |
| `ਲਿਖਤ` | `ਸ਼ੁਰੂ_ਹੁੰਦੀ` 🔎 | startswith |
| `ਲਿਖਤ` | `ਖ਼ਤਮ_ਹੁੰਦੀ` 🔎 | endswith |
| `ਲਿਖਤ` | `ਲੱਭੋ` 🔎 | find |
| `ਲਿਖਤ` | `ਗਿਣੋ` 🔎 | count |
| `ਫ਼ਾਈਲ` | `ਪੜ੍ਹੋ` 🔎 | read |
| `ਫ਼ਾਈਲ` | `ਲਿਖੋ` 🔎 | write |
| `ਫ਼ਾਈਲ` | `ਬੰਦ_ਕਰੋ` 🔎 | close |

## Exceptions

| Sapp | Parent | id |
|---|---|---|
| `ਗਲਤੀ` |  | error |
| `ਮੁੱਲ_ਗਲਤੀ` | `ਗਲਤੀ` | value_error |
| `ਕਿਸਮ_ਗਲਤੀ` | `ਗਲਤੀ` | type_error |
| `ਨਾਮ_ਗਲਤੀ` | `ਗਲਤੀ` | name_error |
| `ਸੂਚਕ_ਗਲਤੀ` | `ਗਲਤੀ` | index_error |
| `ਕੁੰਜੀ_ਗਲਤੀ` | `ਗਲਤੀ` | key_error |
| `ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ` | `ਗਲਤੀ` | zero_division_error |
| `ਗੁਣ_ਗਲਤੀ` 🔎 | `ਗਲਤੀ` | attribute_error |
| `ਯਕੀਨੀ_ਗਲਤੀ` 🔎 | `ਗਲਤੀ` | assertion_error |
| `ਲਿਆਓ_ਗਲਤੀ` 🔎 | `ਗਲਤੀ` | import_error |
| `ਫ਼ਾਈਲ_ਗਲਤੀ` 🔎 | `ਗਲਤੀ` | file_error |
| `ਦੁਹਰਾਓ_ਗਲਤੀ` 🔎 | `ਗਲਤੀ` | recursion_error |

## Special methods

| Sapp | id |
|---|---|
| `__ਸ਼ੁਰੂ__` 🔎 | init |
| `__ਲਿਖਤ__` 🔎 | str |
| `__ਦਾਖਲ__` 🔎 | enter |
| `__ਨਿਕਾਸ__` 🔎 | exit |

## Standard library

| Module | Member |
|---|---|
| `ਗਣਿਤ` | `ਜੜ੍ਹ` |
| `ਗਣਿਤ` | `ਪਾਈ` 🔎 |
| `ਗਣਿਤ` | `ਈ` 🔎 |
| `ਗਣਿਤ` | `ਨਿਰਪੇਖ` 🔎 |
| `ਗਣਿਤ` | `ਹੇਠਲਾ` 🔎 |
| `ਗਣਿਤ` | `ਉੱਪਰਲਾ` 🔎 |
| `ਗਣਿਤ` | `ਘਾਤ` 🔎 |
| `ਗਣਿਤ` | `ਸਾਈਨ` 🔎 |
| `ਗਣਿਤ` | `ਕੋਸਾਈਨ` 🔎 |
| `ਗਣਿਤ` | `ਲਘੂਗਣਕ` 🔎 |
| `ਸਮਾਂ` | `ਹੁਣ` 🔎 |
| `ਸਮਾਂ` | `ਠਹਿਰੋ` 🔎 |
