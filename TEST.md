# Test: PRE-MIX

Two M457 4×2 pre-mixers, the M457A master and ten M450 radio mixers.

## Automated test

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca), where this repo is a
submodule):

```sh
node tools/module-test.mjs PreMix.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| Links | Each link in the Markdown and HTML of this repo goes to a file that git tracks, and each `#anchor` goes to a heading. |
| `cargo test -p wbs-premix` (in the checkout of the Audio Tap) | The gain laws and the targets. The width of a bus and the add onto it. The flow ids. The devices list (two M457s and the M457A). Each registry parameter reads a value, and each set body parses. A POST to `/api/radiomix` changes the switches and refuses a wrong field. |
| The XTM, headless, on MIXERS → PRE-MIX | Min. 3 modules. M457 and M457A show. No part is outside its module. No script error. |
| `GET /api/premix` (only when the Tap answers on :8467) | Status 200, JSON with the keys `mixers`, `master`, `sens_range` and `level_range` |

Exit 0: each check passed or was skipped. On a failure, the reason is below the summary table. The screenshot is in
the scratch folder.

## Test by hand

Start the Audio Tap (`http://localhost:8467`) and open the XTM.

1. Open MIXERS → PRE-MIX. Pick a source on an M457 INPUT. Make sure that the signal lamp comes on while it has level.
2. Turn SENSITIVITY (−15 … +15 dB) and MIXER LEVEL (OFF … +10 dB). Make sure that the bus level follows.
3. Push A, then B. Make sure that the input goes onto that summing bus.
4. On the M457A, push MIX or EXT for each channel and turn MASTER LEVEL. Make sure that the `wbs-premix-master-…` flow
   and the VU follow.
5. Click the yellow name of a channel and type a name. Make sure that the A or B keys of the M457s show it.

### M450 Radio Mixer

The automated browser test does not open the M450 bucket. Do these steps by hand.

1. Open MIXERS → RADIO MIXER. Make sure that ten modules show.
2. Pick a source at INPUT A. Turn LEVEL. Make sure that the `wbs-radiomix-1-m1` flow follows.
3. Push M2. Make sure that the `wbs-radiomix-1-m2` flow also has sound.
4. Set LEVEL to OFF. Push PHONE. Make sure that the `wbs-radiomix-1-phone` flow has sound.

Last test by hand: not recorded.

## Links

[.github/workflows/links.yml](.github/workflows/links.yml) checks each Markdown link on each push, each pull request
and each week (two at a time; a 429 counts as a pass). To check outside links too, add `--external` to the command
above.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```
