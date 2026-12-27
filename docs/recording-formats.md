# Recording interchange v1

Input must be a local regular file (no links/devices), at most 4 MiB, UTF-8, up to 65,536 data rows of at most 2,048 bytes, 1–16 channels. Delimiters are literal commas: no quotes, comments, blank data rows, escapes or proprietary headers. Header and fields may have surrounding whitespace. Use decimal nonnegative timestamps, not scientific notation; the time column is `time_s`, `time_ms`, `time_us` or `time_ns`. Conversion to nanoseconds must be exact; maximum timestamp 9,000,000,000,000,000 ns. Duration is last minus first timestamp; no extrapolation. Names start with an ASCII letter followed by up to 31 letters, digits or underscores; case matters.

| Layout | Meaning |
|---|---|
| `time_s,channel,state` | Edge/event rows: one named channel per row. Hold last known state; channels are unknown until first observation. Equal times allowed only for distinct channels, applied simultaneously. A repeated state can mark capture end. |
| `time_s,D0,D1,D2` | Snapshot of all named digital channels on each row. Any valid channel names except reserved analog names. Values `0`, `1`, `X`; no implicit fill. |
| `time_s,voltage_v,current_a` | Synchronous V and A, either column alone or both, either order. Finite signed decimal values with absolute magnitude at most 1e30. No mixed digital/analog rows or guessed units. |

Sample rows require strictly increasing timestamps. Uniform sample rate is derived only from equal intervals, never assumed from file extension. CSV carries no instrument identity, declared accuracy, or evidence that it represents physical hardware.

Native JSON uses a deliberately narrow versioned array of ASCII strings. First three entries: schema, provenance, `resolution_ns=unknown` or positive integer precision; subsequent entries are the same header and data rows. No escaped characters or nested values. Example:

```json
["espdoctor.signal.v1","synthetic-fixture","resolution_ns=1000","time_us,TX","0,1","1,0"]
```

Provenance values: `imported-recording`, `external-instrument`, `user-observation`, `synthetic-fixture`, `virtual-probe`. These are declarations, not authentication. Preserve native metadata rather than reclassifying a virtual trace as an instrument capture. `signal import FILE --export NEW.json` validates and converts; `signal inspect FILE` does not write.
