# ਸੱਪ ਸਿੱਖੋ — a short guide to Sapp

ਇਹ ਗਾਈਡ ਸੱਪ ਭਾਸ਼ਾ ਦੀਆਂ ਮੁੱਖ ਗੱਲਾਂ ਦੱਸਦੀ ਹੈ। ਹਰ ਹਿੱਸੇ ਹੇਠ ਅੰਗਰੇਜ਼ੀ ਵਿੱਚ ਛੋਟਾ ਸਾਰ ਹੈ।
*This guide covers the essentials of Sapp. Each section ends with a short English summary.*

## 1. ਪਹਿਲਾ ਪ੍ਰੋਗਰਾਮ

`ਨਮਸਤੇ.sapp` ਨਾਂ ਦੀ ਫ਼ਾਈਲ ਬਣਾਓ:

```sapp
ਲਿਖੋ("ਸਤ ਸ੍ਰੀ ਅਕਾਲ, ਦੁਨੀਆ!")
```

ਫਿਰ ਚਲਾਓ: `sapp run ਨਮਸਤੇ.sapp`

*Create a `.sapp` file and run it with `sapp run`. `ਲਿਖੋ` is `print`.*

## 2. ਮੁੱਲ ਅਤੇ ਕਿਸਮਾਂ

```sapp
ਉਮਰ = ੨੫              # ਪੂਰਨ (ਗੁਰਮੁਖੀ ਜਾਂ ਅੰਗਰੇਜ਼ੀ ਅੰਕ)
ਕੱਦ = 1.75             # ਦਸ਼ਮਲਵ
ਨਾਮ = "ਹਰਪ੍ਰੀਤ"        # ਲਿਖਤ
ਤਿਆਰ = ਸੱਚ            # ਤਰਕ: ਸੱਚ / ਝੂਠ
ਕੁਝ_ਨਹੀਂ = ਖਾਲੀ
ਫਲ = ["ਅੰਬ", "ਸੇਬ"]   # ਸੂਚੀ
ਬਿੰਦੂ = (੩, ੪)        # ਜੁੱਟ
ਉਮਰਾਂ = {"ਜੱਸ": ੩੦}    # ਕੋਸ਼
ਰੰਗ = {"ਲਾਲ", "ਨੀਲਾ"}  # ਸਮੂਹ
ਲਿਖੋ(ਕਿਸਮ(ਉਮਰ), ਲੰਬਾਈ(ਨਾਮ))
```

ਲਿਖਤ ਦੀ ਲੰਬਾਈ ਅੱਖਰਾਂ ਵਿੱਚ ਗਿਣੀ ਜਾਂਦੀ ਹੈ ਜਿਵੇਂ ਪਾਠਕ ਵੇਖਦਾ ਹੈ: `ਲੰਬਾਈ("ਪੰਜਾਬ")` ੩ ਹੈ।
ਇੱਕ ਗਿਣਤੀ ਵਿੱਚ ਦੋਵੇਂ ਅੰਕ-ਪ੍ਰਣਾਲੀਆਂ ਨਹੀਂ ਮਿਲਾ ਸਕਦੇ।

*Integers (any size), floats, text, booleans, None, list, tuple, dict and set.
Digits may be Gurmukhi or ASCII, but not mixed in one number. Text length
counts grapheme clusters: `ਲੰਬਾਈ("ਪੰਜਾਬ")` is 3. Note that `ਤਰਕ` (bool) is not
a number: `ਸੱਚ + ੧` is an error.*

## 3. ਸ਼ਰਤਾਂ ਅਤੇ ਚੱਕਰ

```sapp
ਜੇ ਉਮਰ < ੧੮:
    ਲਿਖੋ("ਨਾਬਾਲਗ")
ਨਹੀਂ ਤਾਂ ਜੇ ਉਮਰ < ੬੦:
    ਲਿਖੋ("ਬਾਲਗ")
ਨਹੀਂ ਤਾਂ:
    ਲਿਖੋ("ਬਜ਼ੁਰਗ")

ਹਰ ਨ ਵਿੱਚ ਲੜੀ(੫):
    ਜੇ ਨ == ੩:
        ਅੱਗੇ          # continue
    ਲਿਖੋ(ਨ)

ਗਿਣਤੀ = ੦
ਜਦੋਂ ਤੱਕ ਗਿਣਤੀ < ੩:
    ਗਿਣਤੀ += ੧
    ਜੇ ਗਿਣਤੀ == ੨:
        ਰੁਕੋ          # break
```

*`ਜੇ / ਨਹੀਂ ਤਾਂ ਜੇ / ਨਹੀਂ ਤਾਂ` are if / elif / else; `ਹਰ … ਵਿੱਚ` is `for … in`;
`ਜਦੋਂ ਤੱਕ` is `while`; `ਰੁਕੋ` and `ਅੱਗੇ` are break and continue.
Phrase keywords such as `ਨਹੀਂ ਤਾਂ` must stay on one line.*

## 4. ਕਾਰਜ

```sapp
ਕਾਰਜ ਜੋੜੋ_ਦੋ(ਕ, ਖ=੧੦):
    ਮੋੜੋ ਕ + ਖ

ਲਿਖੋ(ਜੋੜੋ_ਦੋ(੧), ਜੋੜੋ_ਦੋ(੧, ਖ=੨))

ਵਰਗ = ਝੱਟ ਕ: ਕ * ਕ
ਲਿਖੋ(ਵਰਗ(੭))
```

ਮੂਲ ਮੁੱਲ (default) ਹਰ ਵਾਰ ਬੁਲਾਉਣ ਤੇ ਨਵੇਂ ਬਣਦੇ ਹਨ, ਇਸ ਲਈ `ਸ=[]` ਸੁਰੱਖਿਅਤ ਹੈ।

*`ਕਾਰਜ` defines a function, `ਮੋੜੋ` returns, `ਝੱਟ` is lambda. Default values are
evaluated at every call (unlike Python), so mutable defaults are safe.*

## 5. ਸ਼੍ਰੇਣੀਆਂ

```sapp
ਸ਼੍ਰੇਣੀ ਜਾਨਵਰ:
    ਕਾਰਜ __ਸ਼ੁਰੂ__(ਆਪ, ਨਾਮ):
        ਆਪ.ਨਾਮ = ਨਾਮ

    ਕਾਰਜ __ਲਿਖਤ__(ਆਪ):
        ਮੋੜੋ "ਜਾਨਵਰ: " + ਆਪ.ਨਾਮ

ਸ਼੍ਰੇਣੀ ਕੁੱਤਾ(ਜਾਨਵਰ):
    ਕਾਰਜ ਬੋਲੋ(ਆਪ):
        ਮੋੜੋ "ਭੌਂ ਭੌਂ"

ਮੋਤੀ = ਕੁੱਤਾ("ਮੋਤੀ")
ਲਿਖੋ(ਮੋਤੀ, ਮੋਤੀ.ਬੋਲੋ(), ਕਿਸਮ_ਹੈ(ਮੋਤੀ, ਜਾਨਵਰ))
```

*`ਸ਼੍ਰੇਣੀ` is class (single inheritance). `__ਸ਼ੁਰੂ__` is the constructor,
`__ਲਿਖਤ__` gives the text form, `ਆਪ` is the conventional name for self,
`ਮੂਲ()` is super.*

## 6. ਗਲਤੀਆਂ

```sapp
ਕੋਸ਼ਿਸ਼:
    ਲਿਖੋ(੧੦ / ੦)
ਫੜੋ ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ ਵਜੋਂ ਗ:
    ਲਿਖੋ("ਗਲਤੀ:", ਗ)
ਅਖੀਰ:
    ਲਿਖੋ("ਇਹ ਹਮੇਸ਼ਾ ਚੱਲਦਾ ਹੈ")

ਸ਼੍ਰੇਣੀ ਮੇਰੀ_ਗਲਤੀ(ਗਲਤੀ):
    ਛੱਡੋ

ਸੁੱਟੋ ਮੇਰੀ_ਗਲਤੀ("ਕੁਝ ਗਲਤ ਹੋਇਆ")
```

ਨਾ ਫੜੀ ਗਲਤੀ ਪੰਜਾਬੀ ਵਿੱਚ ਪਿੱਛਾ (traceback) ਛਾਪਦੀ ਹੈ।

*`ਕੋਸ਼ਿਸ਼ / ਫੜੋ / ਅਖੀਰ` are try / except / finally, `ਸੁੱਟੋ` is raise. Your own
exceptions inherit from `ਗਲਤੀ`. Uncaught errors print a Punjabi traceback.*

## 7. ਮੋਡੀਊਲ ਅਤੇ ਫ਼ਾਈਲਾਂ

```sapp
ਗਣਿਤ ਤੋਂ ਲਿਆਓ ਜੜ੍ਹ, ਪਾਈ
ਲਿਖੋ(ਜੜ੍ਹ(੧੬), ਪਾਈ)

ਨਾਲ ਖੋਲ੍ਹੋ("ਨੋਟ.txt", "ਲ") ਵਜੋਂ ਫ:
    ਫ.ਲਿਖੋ("ਸਤ ਸ੍ਰੀ ਅਕਾਲ\n")

ਨਾਲ ਖੋਲ੍ਹੋ("ਨੋਟ.txt") ਵਜੋਂ ਫ:
    ਲਿਖੋ(ਫ.ਪੜ੍ਹੋ())
```

ਹਰ `.sapp` ਫ਼ਾਈਲ ਇੱਕ ਮੋਡੀਊਲ ਹੈ: `ਲਿਆਓ ਮੇਰਾ_ਮੋਡੀਊਲ` ਨਾਲ `ਮੇਰਾ_ਮੋਡੀਊਲ.sapp` ਲੋਡ ਹੁੰਦਾ ਹੈ।

*`ਮੋਡੀਊਲ ਤੋਂ ਲਿਆਓ ਨਾਮ` is `from module import name` (Punjabi word order).
Each `.sapp` file is a module. `ਨਾਲ` (with) closes files automatically.
File modes: `"ਪ"`/`"r"` read, `"ਲ"`/`"w"` write, `"ਜ"`/`"a"` append.*

## 8. ਸੰਦ (tools)

- `sapp fmt ਫ਼ਾਈਲ.sapp` — ਕੋਡ ਨੂੰ ਮਿਆਰੀ ਰੂਪ ਦਿੰਦਾ ਹੈ (formats code; keywords get their standard spelling)
- `sapp repl` — ਗੱਲਬਾਤੀ ਢੰਗ (interactive mode)
- VS Code: `editors/vscode` (highlighting, errors as you type, formatting)

ਸਾਰੇ ਅੰਦਰੂਨੀ ਕਾਰਜ ਅਤੇ ਢੰਗ: [`builtins.md`](builtins.md)। ਸਾਰੀਆਂ ਗਲਤੀਆਂ: [`errors.md`](errors.md)।

*All built-ins and methods are listed in `builtins.md`; all diagnostics in `errors.md`.*
