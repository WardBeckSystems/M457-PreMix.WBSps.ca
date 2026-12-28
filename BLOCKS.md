# Block diagrams: PreMix.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M450 Radio Mixer (ten in the rack)

Read from: [rust/src/radio.rs](rust/src/radio.rs), [rust/src/mix.rs](rust/src/mix.rs)

```mermaid
flowchart LR
    M450__inputs(["INPUT A / B"])
    M450__select{{"INPUT KEYS"}}
    M450__input_meter>"INPUT METER"]
    M450__level[/"LEVEL"\]
    M450__keys["M1 / M2 KEYS"]
    M450__phone{{"PHONE KEY"}}
    M450__meters>"OUTPUT METERS"]
    M450__master_outputs(["M1 / M2 OUT"])
    M450__phone_output(["PHONE OUT"])
    M450__inputs --> M450__select
    M450__select --> M450__level
    M450__level --> M450__keys
    M450__keys --> M450__master_outputs
    M450__select --> M450__input_meter
    M450__select --> M450__phone
    M450__phone --> M450__phone_output
    M450__keys --> M450__meters
    M450__phone --> M450__meters
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| INPUT A / B | input | Two flows | – |
| INPUT KEYS | switch | One of the two inputs is heard; no cross-fade | – |
| INPUT METER | meter | Peak of the picked input | – |
| LEVEL | gain | -60 (off) to +10 dB to M1 and M2; gain ramp with a 10 ms time constant | – |
| M1 / M2 KEYS | mute | Each output on or off, through the same ramp | – |
| PHONE KEY | switch | Picked input at unity, before LEVEL | – |
| OUTPUT METERS | meter | Peak of M1, M2 and PHONE | – |
| M1 / M2 OUT | output | Two flows | – |
| PHONE OUT | output | One flow | – |

## M457 Pre-Mixer Module (two in the rack)

Read from: [rust/src/worker.rs](rust/src/worker.rs), [rust/src/mix.rs](rust/src/mix.rs), [rust/src/lib.rs](rust/src/lib.rs)

```mermaid
flowchart LR
    M457__input(["INPUTS 1-4"])
    M457__sense[/"SENSITIVITY"\]
    M457__input_meter>"INPUT METER"]
    M457__level[/"MIX LEVEL"\]
    M457__assign{{"BUS A / B KEYS"}}
    M457__sum(("BUS A / B SUM"))
    M457__bus_meter>"BUS METERS"]
    M457__output(["PRE MIX OUT A / B"])
    M457__input --> M457__sense
    M457__sense --> M457__level
    M457__level --> M457__assign
    M457__assign --> M457__sum
    M457__sum --> M457__output
    M457__sense --> M457__input_meter
    M457__sum --> M457__bus_meter
    M457__sum --> M457A__mix
    M457A__mix["M457A · MIX A / B"]:::outside
    classDef outside stroke-dasharray: 4 4
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| INPUTS 1-4 | input | Four flows per module, at the width of each flow | `premix/m457/N/input` `premix/m457-2/N/input` |
| SENSITIVITY | gain | Trim -15 to +15 dB; one ramped gain together with MIX | `premix/m457/N/sens` `premix/m457-2/N/sens` |
| INPUT METER | meter | Peak after SENSITIVITY, before MIX | – |
| MIX LEVEL | gain | -60 (off) to +10 dB; gain ramp with a 10 ms time constant | `premix/m457/N/level` `premix/m457-2/N/level` |
| BUS A / B KEYS | switch | Puts the input on bus A, bus B or both | `premix/m457/N/a` `premix/m457-2/N/a` `premix/m457/N/b` `premix/m457-2/N/b` |
| BUS A / B SUM | mixer | Adds channel to channel; each bus is as wide as its widest input | – |
| BUS METERS | meter | Peak of bus A and bus B | – |
| PRE MIX OUT A / B | output | Two flows per module | – |

## M457A Pre-Mixer Master Module

Read from: [rust/src/worker.rs](rust/src/worker.rs), [rust/src/mix.rs](rust/src/mix.rs)

```mermaid
flowchart LR
    M457A__external(["EXTERNAL A / B"])
    M457A__mix(("MIX A / B"))
    M457A__source{{"MIX / EXT"}}
    M457A__level[/"MASTER LEVEL"\]
    M457A__meter>"MASTER METERS"]
    M457A__output(["MASTER A / B OUT"])
    M457A__mix --> M457A__source
    M457A__external --> M457A__source
    M457A__source --> M457A__level
    M457A__level --> M457A__output
    M457A__level --> M457A__meter
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| EXTERNAL A / B | input | One flow per channel, patched at UNITY INPUT | `premix/master/a/ext` `premix/master/b/ext` |
| MIX A / B | mixer | Sum of bus A (or B) of the two M457 modules at unity | – |
| MIX / EXT | switch | Each channel takes the summed bus or its external flow | `premix/master/a/source` `premix/master/b/source` |
| MASTER LEVEL | gain | -60 (off) to +10 dB; gain ramp with a 10 ms time constant | `premix/master/a/level` `premix/master/b/level` |
| MASTER METERS | meter | Peak of each master channel | – |
| MASTER A / B OUT | output | Two flows | – |
