# M457-PreMix.WBSps.ca: the PRE-MIXERS bucket

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M450 Radio Mixer (ten in the rack)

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

### M457 Pre-Mixer Module (two in the rack)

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

### M457A Pre-Mixer Master Module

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

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **M450 Radio Mixer** | TWO INPUTS, ONE BIG KNOB, M1 AND M2 | [#radiomix](https://xtm.wbsps.ca/#radiomix) | new module | [wbs-premix](https://github.com/WardBeckSystems/M457-PreMix.WBSps.ca/tree/main/rust/src) |
| **M457 Pre-Mixer Module** | FOUR INPUTS ONTO BUSES A AND B | [#premix](https://xtm.wbsps.ca/#premix) | [M457](https://github.com/WardBeckSystems/MODULES.ROUTING.M457-Pre-Mixer-Module) | [wbs-premix](https://github.com/WardBeckSystems/M457-PreMix.WBSps.ca/tree/main/rust/src) |
| **M457A Pre-Mixer Master Module** | THE MASTER LEVEL OF BUSES A AND B | [#premix](https://xtm.wbsps.ca/#premix) | [M457A](https://github.com/WardBeckSystems/MODULES.ROUTING.M457A-Pre-Mixer-Master-Module) | [wbs-premix](https://github.com/WardBeckSystems/M457-PreMix.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

The PRE-MIXERS bucket of the Ward-Beck XTM: two M457 Pre-Mixer modules and the M457A Pre-Mixer Master, after the
Ward-Beck modules (1975|8). Ten modules, one bucket.

This repository also holds the **M450 RADIO MIXER**, a second bucket of ten modules (see
[M450 Radio Mixer](#m450-radio-mixer)).

- The XTM shows the pre-mixers under **MIXERS → PRE-MIX**, and the M450 under **MIXERS → RADIO MIXER**.
- The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) does the mixing (crate
  `wbs-premix`, `/api/premix`).
- The user asked for it (user, 2026-12-06: "in the mixer tab I would like a rack of M457 Pre-Mixer Module", "4 plus a
  summing point so that's 4 modules wide", "each needs a red input selector source").

An M457 is a 4 × 2 pre-mixer: four inputs, each with its SENSITIVITY, its MIXER LEVEL and two assign keys onto the A
and B summing buses. Each input is one module wide. The M457A has two channels (two modules). Each channel takes the
mix or an EXTERNAL input to its MASTER LEVEL. The bucket has six N-channel output flows, `wbs-premix-…`. A bus is as
wide as the widest input on it. The gains move on a 10 ms ramp.

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

- M450 Radio Mixer
- M457 Pre-Mixer Module
- M457A Pre-Mixer Master Module

### M450 Radio Mixer

#### What it is for

The M450 is a small mixer for one position: two sources, one large knob and two outputs. Use it where a person needs one level control and no console, such as a news desk.

#### How it works

One of the two inputs goes to the LEVEL knob, and from there to the outputs M1 and M2. PHONE sends the same input to a headphone output, before the knob. Only one input works at a time. The Audio Tap mixes at 48 kHz. The bucket has ten M450 modules, and each has its own three output flows.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **INPUT A** | Selects the flow of input A. |
| 2 | **INPUT B** | Selects the flow of input B. |
| 3 | **INPUT keys** | Select the input that you hear, A or B. One releases the other. A is in at the start. |
| 4 | **LEVEL** | Sets the level to the outputs from OFF to +10 dB. It starts at 0 dB. |
| 5 | **M1** | Sends the sound to output M1. It starts on. |
| 6 | **M2** | Sends the sound to output M2. It starts off. |
| 7 | **PHONE** | Sends the input to the phone output, before LEVEL. |
| 8 | **Number** | Shows which of the ten mixers this is. |

#### How to put a news desk on the air

1. Pick the microphone at INPUT A.
2. Turn LEVEL to OFF.
3. Push A, then M1.
4. Pick M450 RADIO MIXER with the number and M1 as the source of a console channel.
5. Turn LEVEL up while the presenter talks.

**Result:** The console channel gets the microphone, and the desk controls its level.

#### How to listen to a source before it goes on the air

1. Pick the source at INPUT B.
2. Turn LEVEL to OFF.
3. Push B, then PHONE.
4. Pick the PHONE flow of this mixer at an INPUT list of the MONITOR bucket.

**Result:** You hear the source in the headphones, and M1 and M2 stay silent.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| INPUT B has a flow, but you do not hear it. | The key A is in. | Push B. |
| PHONE is in, but the headphones are silent. | PHONE is an output flow. It does not go to the headphones by itself. | Select that flow at the monitor or on a console channel. |
| A text at the foot shows an error. | The flow does not fit, for example because it does not run at 48 kHz. | Set the sender to 48 kHz. |

#### Good to know

- The face has no meter. Look at the level on the module that takes the output.

### M457 Pre-Mixer Module

#### What it is for

The M457 makes one or two small mixes from up to eight sources before they go to the console. Use it when a group of microphones must use only one or two channels.

#### How it works

Each input goes through SEN and MIX to bus A, to bus B or to both. The Audio Tap makes the sum at 48 kHz. A bus is as wide as its widest input. The first module has inputs 1 to 4, and the second has inputs 5 to 8. Each module has its own flows for A and B. The M457A masters take the buses of the two modules together.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Source screens** | Select the flow of each input. |
| 2 | **Tape** | Holds the name of the input. Click it to write. |
| 3 | **SEN** | The outer ring sets the sensitivity from −15 to +15 dB. It starts at 0 dB. |
| 4 | **MIX** | The inner knob sets the level in the mix from OFF to +10 dB. It starts at 0 dB. |
| 5 | **Green lamp** | Lights while the input is louder than −50 dBFS. |
| 6 | **A** | Sends the input to bus A. It starts on. |
| 7 | **B** | Sends the input to bus B. It starts off. |
| 8 | **Bus names** | Show the names of the two buses. You write them on the M457A. |

#### How to mix four microphones to one channel

1. Pick a microphone at each of the four inputs.
2. Ask each person to talk: the green lamp must light.
3. Turn SEN until all voices have the same level.
4. Turn MIX for the balance.
5. Pick the bus A flow of the module on a console channel.

**Result:** One console channel carries the four microphones.

#### How to make a second mix without one source

1. Push B on all inputs but that one.
2. Pick the bus B flow of the module at the receiver.

**Result:** The receiver hears the mix without that source. Bus A does not change.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The green lamp is dark. | The flow is silent or under −50 dBFS. | Look at the sender, then turn SEN up. |
| The lamp is lit, but the input is not in the mix. | A and B are both out, or MIX is at OFF. | Push A, and turn MIX to 0 dB. |
| The mix is too loud when all people talk. | The inputs add up. | Turn MIX of each input down. |

### M457A Pre-Mixer Master Module

#### What it is for

The M457A is the master of one bus of the pre-mixer. Use it to set the level that goes to the console and to read it on a VU meter. It can also put another source in place of the mix.

#### How it works

The master takes the bus of the two M457 modules (MIX) or a flow of its own (EXT). MASTER LEVEL sets the level of the output flow. The first M457A is for bus A and the second is for bus B. The outputs are wbs-premix-master-a and wbs-premix-master-b, made by the Audio Tap.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Name screen** | Holds the name of the bus, 8 characters at most. The keys of the M457 show the same name. |
| 2 | **VU meter** | Shows the level of the master. 0 VU is −20 dBFS. |
| 3 | **MIX** | Takes the sum of the bus of the two M457 modules. |
| 4 | **EXT** | Takes the flow of the UNITY INPUT in place of the mix. |
| 5 | **UNITY INPUT** | Selects the external flow. A pick here also selects EXT. |
| 6 | **MASTER LEVEL** | Sets the output level from OFF to +10 dB. It starts at 0 dB. |

#### How to line up the pre-mix

1. Push MIX.
2. Turn MASTER LEVEL to 0 dB.
3. Ask the people to talk at a normal level.
4. Set MIX on the M457 inputs until the needle moves near 0 VU.
5. Pick the master flow on a console channel.

**Result:** The console gets the pre-mix at its line-up level.

#### How to replace the mix with another source

1. Pick the other flow at UNITY INPUT.
2. Make sure that EXT is in.
3. Push MIX to go back.

**Result:** The output carries the other source at the same MASTER LEVEL, and no receiver needs a change.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The mix went away after a pick at UNITY INPUT. | The pick also selects EXT. | Push MIX. |
| The needle rests, but the M457 has signal. | EXT is in, or no input has the key of this bus. | Push MIX, then push A or B on the inputs. |
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the M457 Pre-Mixer Module" height="420">
<img src="docs/front-m457a.png" alt="The front of the M457A Pre-Mixer Master Module" height="420">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: PREMIX in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number M457 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#radiomix](https://xtm.wbsps.ca/#radiomix) and [#premix](https://xtm.wbsps.ca/#premix). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**M450 Radio Mixer**

1. PICK the source at INPUT A.
2. PICK the source at INPUT B.
3. PUSH the INPUT key you want.
4. TURN LEVEL to set the output.
5. PUSH M1 or M2 to send it on.
6. PUSH PHONE to listen first.
7. LISTEN in the headphones.

**M457 Pre-Mixer Module**

1. PICK the source at INPUT 1.
2. TURN SEN to line up the level.
3. TURN MIX to set the mix.
4. PUSH the key above A until it lights.
5. WATCH the green lamp light with the sound.

**M457A Pre-Mixer Master Module**

1. PUSH the key above MIX.
2. TURN MASTER LEVEL to set the output.
3. PICK a source at UNITY INPUT.
4. PUSH EXT to hear that source instead.
5. WATCH the needle. 0 is −20 dBFS.
<!-- /made:use -->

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

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| M457 | in | the MXL flow that you pick | 1, 6 | – |
| M457 | out | `wbs-premix-m457-a`, `wbs-premix-m457-b`, `wbs-premix-m457-<n>-a`, `wbs-premix-m457-<n>-b` | 1, 6 | – |
| M457A | in | `wbs-premix-m457-a`, `wbs-premix-m457-<n>-a`, `wbs-premix-m457-b`, `wbs-premix-m457-<n>-b` | – | – |
| M457A | out | `wbs-premix-master-a`, `wbs-premix-master-b` | – | – |

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `premix/m457/1/sens` is `GetPremixM4571Sens` and `SetPremixM4571Sens`; by OSC, the address `/premix/m457/1/sens`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/premix`**: gives both M457s (their four inputs, the flows and peaks of their buses), the two master channels

```json
{
  "mixers": {
    "M457": {
      "id": "M457",
      "inputs": ["… 4 items"],
      "out_a": "wbs-premix-m457-a",
      "out_b": "wbs-premix-m457-b",
      "a_dbfs": [-120],
      "…": "3 more keys"
    },
    "M457.2": {
      "id": "M457.2",
      "inputs": ["… 4 items"],
      "out_a": "wbs-premix-m457-2-a",
      "out_b": "wbs-premix-m457-2-b",
      "a_dbfs": [-120],
      "…": "3 more keys"
    }
  },
  "master": {
    "a": {
      "source": "mix",
      "ext": "",
      "ext_label": "",
      "level_db": 0,
      "dbfs": [-120],
      "…": "2 more keys"
    },
    "b": {
      "source": "mix",
      "ext": "",
      "ext_label": "",
      "level_db": 0,
      "dbfs": [-120],
      "…": "2 more keys"
    }
  },
  "sens_range": [-15, 15],
  "level_range": [-60, 10]
}
```

**`POST /api/premix`**. The answer is the new state, as `GET` gives it.

```jsonc
{"id":"M457","input":1,"flow":"wbs-flow-ref-tone"}
{"id":"M457","input":1,"level_db":-6}
```
<!-- /made:api -->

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

## Parameters

<!-- made:params -->
| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `premix/m457/<n>/sens`, n = 1 … 4 | M457 INPUT 1 · SENSITIVITY | number | −15 … 15 | dB | 0.1 | get, set |
| `premix/m457/<n>/level`, n = 1 … 4 | M457 INPUT 1 · LEVEL | number | −60 … 10 | dB | 0.1 | get, set |
| `premix/m457/<n>/a`, n = 1 … 4 | M457 INPUT 1 · A | bool | true, false | – | – | get, set |
| `premix/m457/<n>/b`, n = 1 … 4 | M457 INPUT 1 · B | bool | true, false | – | – | get, set |
| `premix/m457/<n>/input`, n = 1 … 4 | M457 INPUT 1 · SOURCE | text | – | – | – | get, set |
| `premix/m457-2/<n>/sens`, n = 1 … 4 | M457.2 INPUT 1 · SENSITIVITY | number | −15 … 15 | dB | 0.1 | get, set |
| `premix/m457-2/<n>/level`, n = 1 … 4 | M457.2 INPUT 1 · LEVEL | number | −60 … 10 | dB | 0.1 | get, set |
| `premix/m457-2/<n>/a`, n = 1 … 4 | M457.2 INPUT 1 · A | bool | true, false | – | – | get, set |
| `premix/m457-2/<n>/b`, n = 1 … 4 | M457.2 INPUT 1 · B | bool | true, false | – | – | get, set |
| `premix/m457-2/<n>/input`, n = 1 … 4 | M457.2 INPUT 1 · SOURCE | text | – | – | – | get, set |
| `premix/master/a/source` | M457A MASTER A · SOURCE | enum | mix, ext | – | – | get, set |
| `premix/master/a/ext` | M457A MASTER A · EXT | text | – | – | – | get, set |
| `premix/master/a/level` | M457A MASTER A · LEVEL | number | −60 … 10 | dB | 0.1 | get, set |
| `premix/master/b/source` | M457A MASTER B · SOURCE | enum | mix, ext | – | – | get, set |
| `premix/master/b/ext` | M457A MASTER B · EXT | text | – | – | – | get, set |
| `premix/master/b/level` | M457A MASTER B · LEVEL | number | −60 … 10 | dB | 0.1 | get, set |

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-premix`](https://github.com/WardBeckSystems/M457-PreMix.WBSps.ca/tree/main/rust/src)

<details>
<summary>33 public items</summary>

| Public item | What it does |
|---|---|
| `fn status() -> Value` | Gives the state for GET /api/premix: both M457s, the master, and the ranges. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives the devices of the bucket (GET /api/plugins): the two M457 pre-mixers and the M457A master. |
| `fn post(body: &Map<String, Value>) -> Result<Value, String>` | Does one POST /api/premix: an input of an M457, or a channel of the M457A. |
| `enum MixerId` (`body`) | The id of an M457. |
| `enum MasterId` (`body`) | The id of the M457A. |
| `enum Bus` (`body`) | A channel of the M457A. |
| `struct InputSet` (`body`) | A change to one input of an M457: `id`, `input` and the keys that change. |
| `struct MasterSet` (`body`) | A change to one channel of the M457A: the channel and the keys that change. |
| `enum PremixPost` (`body`) | The POST /api/premix body: one input of an M457, or one channel of the M457A. |
| `fn parse(body: &Map<String, Value>) -> Result<PremixPost, String>` (`body`) | Reads a POST /api/premix body, whole, before anything changes. |
| `fn level_gain(level_decibels: f64) -> f64` | Gives the gain of a LEVEL in decibels. |
| `fn sensitivity_gain(sensitivity_decibels: f64) -> f64` | Gives the gain of a SENSITIVITY in decibels, held in SENSITIVITY_RANGE. |
| `fn width(input_channel_counts: impl Iterator<Item = usize>) -> usize` | Gives the width of a bus: the widest input on it, at least one channel, at most MAXIMUM_CHANNELS. |
| `fn add_into(destination: &mut [Vec<f64>], source: &[Vec<f64>], gains: &[f64])` | Adds `source` × `gains` (one gain for each sample) into `destination`. |
| `fn plug()` | Plugs the pre-mixers into the host, and starts them 3 seconds later. |
| `const INSTANCES: usize = 10` (`radio`) | How many M450 fill the bucket. |
| `fn output_id(instance: usize, slot: usize) -> String` (`radio`) | Gives the id of output `slot` of M450 `instance` (counted from 0). |
| `fn status(instance: usize) -> Value` (`radio`) | Gives the state of M450 `instance` (counted from 0). |
| `fn status_all() -> Value` (`radio`) | Applies POST /api/radiomix and gives the new state. |
| `fn post(body: &Map<String, Value>) -> Result<Value, String>` (`radio`) | Applies POST /api/radiomix to the M450 named by `n` (1 ... |
| `fn devices() -> Vec<wbs_plugin::Device>` (`radio`) | Gives the devices of the ten M450 for GET /api/plugins. |
| `struct PremixInput` (`types`) | One input of an M457. |
| `struct Mixer` (`types`) | One M457 pre-mixer. |
| `enum Source` (`types`) | What a channel of the M457A plays. |
| `struct MasterChannel` (`types`) | One channel (A or B) of the M457A master. |
| `struct Master` (`types`) | The two channels of the M457A. |
| `struct Premix` (`types`) | The GET /api/premix reply: both M457s, the M457A and the ranges of the knobs. |
| `const MIXERS: [&str; 2] = ["M457", "M457.2"]` | The ids of the two pre-mixers in the bucket. |
| `const SENSITIVITY_RANGE: [f64; 2] = [-15.0, 15.0]` | The range of SENSITIVITY, decibels. |
| `const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0]` | The range of MIXER LEVEL and MASTER LEVEL, decibels. |
| `fn out_id(mixer: &str, bus: &str) -> String` | Gives the flow id of bus `bus` ("a" or "b") of a pre-mixer (M457.2, a → `wbs-premix-m457-2-a`). |
| `fn master_id(bus: &str) -> String` | Gives the flow id of a master channel (`wbs-premix-master-a`, `-b`). |
| `fn start()` | Brings back the bucket as it was saved, and starts the worker: the receivers open and the six transmitters come on. |

</details>

### Face

| Export | File | What it is |
|---|---|---|
| `const radioKnob` | [web/M450.ts](web/M450.ts) | The big LEVEL knob. |
| `const radioPanel` | [web/M450.ts](web/M450.ts) | The panel of the module: two strips wide. |
| `radioModuleHtml(radioNumber)` | [web/M450.ts](web/M450.ts) | Draws the module (two strips wide, one section). |
| `const STRIP` | [web/M457.ts](web/M457.ts) | The width of one module, millimetres. |
| `const tapes` | [web/M457.ts](web/M457.ts) | The masking tapes below the sources of the inputs. |
| `const escapeHtml` | [web/M457.ts](web/M457.ts) | Escapes text for HTML (HyperText Markup Language). |
| `const sensitivityKnob` | [web/M457.ts](web/M457.ts) | Makes the SENSITIVITY knob of input `inputNumber`. |
| `const levelKnob` | [web/M457.ts](web/M457.ts) | Makes the MIXER LEVEL knob of input `inputNumber`. |
| `const inputPanel` | [web/M457.ts](web/M457.ts) | Makes the panel of input `inputNumber`. |
| `pick(attributes, current, label, name, empty)` | [web/M457.ts](web/M457.ts) | Draws a red input selector: any MXL flow but the outputs of the bucket. |
| `mixerModulesHtml(id)` | [web/M457.ts](web/M457.ts) | Draws M457 `id`: its four inputs, a narrow module each. |
| `const masterKnob` | [web/M457A.ts](web/M457A.ts) | Makes the MASTER LEVEL knob of channel `channel`. |
| `const masterPanel` | [web/M457A.ts](web/M457A.ts) | Makes the panel of channel `channel`. |
| `masterModulesHtml()` | [web/M457A.ts](web/M457A.ts) | Draws the two modules of the M457A. |
| `class PremixView` | [web/index.ts](web/index.ts) | The PRE-MIX view: draws the bucket, handles the knobs, keys, picks, names and tapes, and paints the lamps and VUs. |
| `const MIXERS` | [web/premix.ts](web/premix.ts) | The ids of the two pre-mixers. |
| `const OWN` | [web/premix.ts](web/premix.ts) | The outputs of the bucket. |
| `const premix` | [web/premix.ts](web/premix.ts) | The one client of the PRE-MIX bucket. |
| `const BUS_NAMES` | [web/premix.ts](web/premix.ts) | The names of the buses, read from this browser at the start. |
| `const busName` | [web/premix.ts](web/premix.ts) | Gives the name of a bus in upper case, or "A" / "B". |
| `const setBusName` | [web/premix.ts](web/premix.ts) | Keeps the name of a bus in this browser. |
| `const RADIO_COUNT` | [web/radio.ts](web/radio.ts) | How many M450 fill the bucket. |
| `const radio` | [web/radio.ts](web/radio.ts) | The one client of the M450. |
| `class RadioMixView` | [web/radiomix.ts](web/radiomix.ts) | – |

`data-*` handles (the code looks for them): `data-ir-key`, `data-ir-lamp`, `data-ir-mod`, `data-ir-val`, `data-ir-vu`, `data-mtape`, `data-pm`, `data-pm-bus`, `data-pm-bus-name`, `data-pm-ext`, `data-pm-input`, `data-pm-mixer`, `data-rack-align`, `data-rm-flow`, `data-rm-n`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-card`, `data-dm-cols`, `data-dm-rows`, `data-rack-units`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-premix` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/PreMix.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-premix = { path = "../../PreMix.WBSps.ca/rust" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
//! Mixes a mono and a stereo input onto one bus, with the gain laws of the M457.
use wbs_premix::{add_into, level_gain, sensitivity_gain, width};

fn main() {
    let inputs = [vec![vec![0.5; 4]], vec![vec![0.25; 4]; 2]];
    // SENSITIVITY +6 decibels, MIXER LEVEL -6 decibels: unity. The bus is as wide as its widest input.
    let gain = sensitivity_gain(6.0) * level_gain(-6.0);
    let mut bus = vec![vec![0.0; 4]; width(inputs.iter().map(|input| input.len()))];
    for input in &inputs {
        add_into(&mut bus, input, &[gain; 4]); // one gain for each sample
    }
    println!("{} channels: {:?}", bus.len(), bus);
}
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-premix
cargo run -p wbs-premix --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-premix` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `PreMix.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/app.ts`):

  ```ts
  mountLazy(document.getElementById('radiomixStage'), () => import('../PreMix.WBSps.ca/web/radiomix'), (loaded, element) => new loaded.RadioMixView(element).build());
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

The gain laws and the sum are plain functions with no audio card and no network (`rust/src/mix.rs`): `sens_gain`,
`level_gain`, `width` and `add_into`. Use them for your own mixer of any width. `plug()` is for the Audio Tap: it adds
the whole bucket with its API.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs PreMix.WBSps.ca
```
<!-- /made:test -->

## M450 Radio Mixer

The M450 is one channel of an early radio console. It is two modules wide. Ten M450 fill the bucket.

- The user asked for it (user, 2026-12-22: "the first bucket in mixer needs to be a new module. It is very simple. It
  is a big 2 module wide knob. It has an input switch A and B like an early radio console. It needs 2 inputs. A big
  knob. It feeds M1 or M2 based on switches. Then there is a Phone Button").

| Control | What it does |
|---|---|
| INPUT A, INPUT B selectors | The two flows of the module |
| INPUT keys A, B | Pick the input that the knob works |
| LEVEL | The big knob: OFF, then up to +10 dB |
| M1, M2 | Put the picked input on output M1, M2 or both. A new module has M1 on |
| PHONE | Puts the picked input, before the knob, on the PHONE output |

To use it:

1. Pick a source at INPUT A and at INPUT B.
2. Push the INPUT key that you want.
3. Push M1 or M2.
4. Turn LEVEL.
5. To listen first, push PHONE. Then select the PHONE flow of the module on a monitor.

Module `n` (1 … 10) writes three flows: `wbs-radiomix-<n>-m1`, `wbs-radiomix-<n>-m2` and `wbs-radiomix-<n>-phone`.
The bucket runs at 48 kHz. The Tap shows an error for an input with a different rate. The Tap keeps the ten states in
`radiomix.json` next to its log.

### API (application programming interface)

```
GET  /api/radiomix  {radios: [ten of {id, n, input: "a"|"b", level_db, level_range, m1, m2, phone, flow_a, flow_b,
                    label_a, label_b, outputs: {m1, m2, phone}, dbfs: {input, m1, m2, phone}, error}]}
POST /api/radiomix  {n: 1…10, input?, level_db?, m1?, m2?, phone?, flow_a?, flow_b?}
```

- Without `n`, the POST changes module 1.
- `level_db` is −60 (OFF) to +10. The Tap limits a value outside this range.
- A wrong field refuses the whole POST.
- An input cannot take an output of an M450.
- The answer of a POST is the state of all ten modules.

```sh
curl -s localhost:8467/api/radiomix -d '{"n":1,"flow_a":"wbs-flow-ref-tone","level_db":-6}'
```

The M450 has no registry parameters. Thus NMOS IS-12, Ember+, OSC (Open Sound Control) and the other protocols of the
tree cannot set it.

## Files

| File | Job |
|---|---|
| `web/index.ts` | The rack (`PremixView`): draws the ten modules, handles the knobs, keys, picks, names and tapes, paints the lamps and VUs |
| `web/M457.ts` | The M457 face (one module for each input), and the red pick that both faces use |
| `web/M457A.ts` | The M457A face (one module for each channel) |
| `web/premix.ts` | The client of `/api/premix` (10 polls a second while the rack shows), and the bus names |
| `web/premix.css` | The look of the rack |
| `web/radiomix.ts` | The M450 bucket (`RadioMixView`): draws the ten modules, handles the knob, keys and picks |
| `web/M450.ts` | The M450 face |
| `web/radio.ts` | The client of `/api/radiomix` (10 polls a second while the bucket shows) |
| `rust/src/lib.rs` | The crate root: the state of the rack, the flow ids, `start` |
| `rust/src/mix.rs` | The gain laws, the width of a bus, the add onto a bus |
| `rust/src/worker.rs` | The audio thread: reads the ten receivers, mixes, writes the six transmitters |
| `rust/src/api.rs` | GET and POST /api/premix, and the devices list |
| `rust/src/radio.rs` | The M450: state, `/api/radiomix`, `radiomix.json` and one audio thread for each module |
| `rust/src/store.rs` | `premix.json`: save and restore |
| `rust/src/plugin.rs` | Plugs the rack into the Tap: routes, devices, signal path, parameters |
| `rust/build.rs` | Writes the endpoint catalogue of the plugin |
| `rust/examples/use_it.rs` | The shortest use of the crate |
| `module.json` | The cards of the three modules: their names, their guides and where their code is |
| `test/module-test.json` | The view, the models, the crate and the API keys that `tools/module-test.mjs` checks |

The panel parts come from the XTM's `src/modules/insert-rack.ts`. The masking tape comes from
`src/modules/masking-tape.ts`.

The repo has two clones: the XTM mounts it as `PreMix.WBSps.ca/` (for `web/`), and the Audio Tap mounts it as
`modules/PreMix.WBSps.ca/` and builds `rust/` in its workspace (the `plugin/` contract of the Tap).

## MIDI 2.0

The profile is a draft: [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json). MIDI means Musical
Instrument Digital Interface. It has the `premix/…` parameters of the M457 and the M457A. It names the M450, but it has
no M450 parameter.

## Install

This module is part of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap). You do not
install it alone.

1. Install the Tap. On Linux:

   ```sh
   curl -LO https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap/releases/latest/download/ward-beck-audio-tap-linux.tar.gz
   tar xzf ward-beck-audio-tap-linux.tar.gz
   cd ward-beck-audio-tap-linux
   bash install.sh
   ```

2. Or build the Tap from source:

   ```sh
   git clone --recursive https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
   linux/run.sh       # build and run
   linux/install.sh   # install your build as a user service
   ```

3. Make sure that the Tap answers: `curl -s localhost:8467/api/premix`.
4. Open <https://xtm.wbsps.ca>. The face is part of the XTM.

The Linux build is the proven build. The Windows and macOS builds are developer previews.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
