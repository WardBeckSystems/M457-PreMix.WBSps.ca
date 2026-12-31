# MIDI 2.0 profile: PreMix.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `midi2_profiles.py` of the site building tools; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## premix (bucket MIXERS, 7)

Profile `7D 00 00 07 01`. Resources: ResourceList, DeviceInfo, X-State, X-ParameterList, X-Blocks, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

The order is that of every control protocol of the Tap: the inputs, then the named parameters, then bare numbered controls.

### Inputs (source connected, signal state, level)

| Parameter | Kind |
|---|---|
| `inputs/premix/mNa-read-N/source` | text |
| `inputs/premix/mNa-read-N/state` | enum |
| `inputs/premix/mNa-read-N/level_db` | number |

### Parameters

| Parameter | Kind |
|---|---|
| `premix/m457-2/N/a` | bool |
| `premix/m457-2/N/b` | bool |
| `premix/m457-2/N/input` | text |
| `premix/m457-2/N/level` | number |
| `premix/m457-2/N/sens` | number |
| `premix/m457/N/a` | bool |
| `premix/m457/N/b` | bool |
| `premix/m457/N/input` | text |
| `premix/m457/N/level` | number |
| `premix/m457/N/sens` | number |
| `premix/master/a/ext` | text |
| `premix/master/a/level` | number |
| `premix/master/a/source` | enum |
| `premix/master/b/ext` | text |
| `premix/master/b/level` | number |
| `premix/master/b/source` | enum |

An input reads `null` when nothing is connected, `connected` when the Tap does not measure it, `silent` or `active` when it does. A level is given only while the state is `active`.
