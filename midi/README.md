# MIDI 2.0 profile: PreMix.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `tools/midi2_profiles.py`; do not edit by hand.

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

Profile `7D 00 00 07 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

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
