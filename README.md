# PreMix.WBSps.ca: the PRE-MIXERS bucket

The PRE-MIXERS bucket of the Ward-Beck XTM: two M457 Pre-Mixer modules and the M457A Pre-Mixer Master, after the
Ward-Beck modules (1975|8). Ten modules, one bucket.

- The XTM shows it under **MIXERS → PRE-MIX**.
- The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) does the mixing (crate
  `wbs-premix`, `/api/premix`).
- The user asked for it (user, 2026-12-06: "in the mixer tab I would like a rack of M457 Pre-Mixer Module", "4 plus a
  summing point so that's 4 modules wide", "each needs a red input selector source").

An M457 is a 4 × 2 pre-mixer: four inputs, each with its SENSITIVITY, its MIXER LEVEL and two assign keys onto the A
and B summing buses. Each input is one module wide. The M457A has two channels (two modules). Each channel takes the
mix or an EXTERNAL input to its MASTER LEVEL. The bucket has six N-channel output flows, `wbs-premix-…`. A bus is as
wide as the widest input on it. The gains move on a 10 ms ramp.

## How to use

Use it to mix a few sources into one or two outputs, without the big console. Put each source on an INPUT, set the
levels, and push the key above A or B. The M457A then sets the level of the whole of A and the whole of B.

A new input is already on bus A, with both knobs at 0 dB. So a source that you pick comes out of A at once.

## Controls

M457 (one module for each input):

| Control | What it does |
|---|---|
| INPUT n selector | A red selector: the flow that the input receives (any MXL flow, but not an output of the bucket). |
| Masking tape | A name for the input (this browser keeps it). Click it to write, colour or draw on it. |
| SENSITIVITY | The trim of the input, −15 … +15 dB. |
| MIXER LEVEL | OFF … +10 dB. |
| Signal lamp | On while the input has level. |
| A · B | Put the input on summing bus A, B or both. The name of each bus shows below its key. |

M457A (one module for each channel):

| Control | What it does |
|---|---|
| Yellow name | Click to name the channel. The A or B keys of the M457s show the name. This browser keeps it. |
| VU | The output of the channel (0 VU = −20 dBFS). |
| MIX · EXT | The source: the buses of the M457s, or the EXTERNAL input. |
| UNITY INPUT selector | A red selector: the flow of the EXTERNAL input. |
| MASTER LEVEL | OFF … +10 dB. |

Without the Tap, the modules are dim. The bucket polls and draws only while it shows.

## API

```
GET  /api/premix   {mixers: {M457, M457.2}: {id, inputs: [{flow, label, sens_db, level_db, a, b, dbfs}] ×4,
                   out_a, out_b, a_dbfs, b_dbfs, channels, error}, master: {a, b}: {source: mix|ext, ext, ext_label,
                   level_db, dbfs, out_flow, out_label}, sens_range, level_range}
POST /api/premix   {id: "M457"|"M457.2", input: 1…4, flow?, sens_db?, level_db?, a?, b?}
                   {id: "M457A", ch: "a"|"b", source?: "mix"|"ext", ext?, level_db?}
```

The output flows are `wbs-premix-m457-a`, `-m457-b`, `-m457-2-a`, `-m457-2-b`, `wbs-premix-master-a` and `-master-b`.
The Tap keeps the rack in `premix.json` next to its log. The registry parameters (IS-07, IS-12, the API card, LOGIC)
are `premix/<m457|m457-2>/<n>/sens`, `level`, `a`, `b`, `input`, and `premix/master/<a|b>/source`, `ext`, `level`.

## Reuse it

The gain laws and the sum are plain functions with no audio card and no network (`rust/src/mix.rs`): `sens_gain`,
`level_gain`, `width` and `add_into`. Use them for your own mixer of any width. `plug()` is for the Audio Tap: it adds
the whole bucket with its API.

## Files

| File | Job |
|---|---|
| `web/index.ts` | The rack (`PreMixView`): draws the ten modules, handles the knobs, keys, picks, names and tapes, paints the lamps and VUs |
| `web/M457.ts` | The M457 face (one module for each input), and the red pick that both faces use |
| `web/M457A.ts` | The M457A face (one module for each channel) |
| `web/premix.ts` | The client of `/api/premix` (10 polls a second while the rack shows), and the bus names |
| `web/premix.css` | The look of the rack |
| `rust/src/lib.rs` | The crate root: the state of the rack, the flow ids, `start` |
| `rust/src/mix.rs` | The gain laws, the width of a bus, the add onto a bus |
| `rust/src/worker.rs` | The audio thread: reads the ten receivers, mixes, writes the six transmitters |
| `rust/src/api.rs` | GET and POST /api/premix, and the devices list |
| `rust/src/store.rs` | `premix.json`: save and restore |
| `rust/src/plugin.rs` | Plugs the rack into the Tap: routes, devices, signal path, parameters |
| `rust/build.rs` | Writes the endpoint catalogue of the plugin |
| `rust/examples/use_it.rs` | The shortest use of the crate |
| `module.json` | The cards of the two modules: their names, their guides and where their code is |
| `test/module-test.json` | The view, the models, the crate and the API keys that `tools/module-test.mjs` checks |

The panel parts come from the XTM's `src/modules/insert-rack.ts`. The masking tape comes from
`src/modules/masking-tape.ts`.

The repo has two clones: the XTM mounts it as `PreMix.WBSps.ca/` (for `web/`), and the Audio Tap mounts it as
`modules/PreMix.WBSps.ca/` and builds `rust/` in its workspace (the `plugin/` contract of the Tap).

Test procedure and link check: [TEST.md](TEST.md).

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
