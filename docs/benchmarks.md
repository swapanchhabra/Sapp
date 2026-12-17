# Benchmarks

Recorded at the end of execution phase 8 (roadmap phase 3). Re-run with:

```bash
scripts/bench.sh 5
```

Best of 5 runs, release build, wall-clock time including start-up,
on a 4-core Intel Xeon @ 2.10 GHz cloud container (Linux). Timings on a
shared machine vary by ±20 %.

| Program | Tree-walker (s) | VM (s) | VM speed-up |
|---|---|---|---|
| `ਕੋਸ਼.sapp` | 0.105 | 0.088 | 1.19× |
| `ਚੱਕਰ.sapp` | 0.171 | 0.152 | 1.12× |
| `ਫਿਬ.sapp` | 0.142 | 0.070 | 2.03× |
| `ਲਿਖਤ.sapp` | 0.040 | 0.033 | 1.21× |
| `ਵਸਤੂਆਂ.sapp` | 0.310 | 0.286 | 1.08× |

| Program | What it stresses |
|---|---|
| `ਫਿਬ.sapp` | function calls (recursive Fibonacci, n = 25) |
| `ਚੱਕਰ.sapp` | a module-level `ਹਰ` loop with arithmetic (10⁶ iterations) |
| `ਕੋਸ਼.sapp` | dict and list operations |
| `ਲਿਖਤ.sapp` | text repetition, grapheme counting and joining |
| `ਵਸਤੂਆਂ.sapp` | instances, methods and garbage cycles (exercises the collector) |

## Notes

- The VM is about 2× faster on call-heavy code: locals live in slots and
  closures in cells instead of hash maps.
- At module level both engines look names up in the globals table, so the
  VM's advantage there is small. Caching global lookups is the obvious next
  optimization.
- Both engines share the object model and the cycle collector
  (DECISIONS D018, D022), so the difference is purely dispatch and variables.
