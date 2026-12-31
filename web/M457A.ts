/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M457A Pre-Mixer Master (1975|8), the summing point: two identical channels, A and B.
 *
 * Each channel adds the buses of the M457s with its name (MIX), or takes a 600 Ω EXTERNAL input (SW10: here an
 * interlocked MIX / EXTERNAL pair and a red input selector for EXTERNAL). Then comes its MASTER LEVEL, and a VU
 * (volume unit) meter on the output. The TAP transmits wbs-premix-master-a / -b.
 *
 * Why a separate file: each module face has its own file. Used by: index.ts.
 */

import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml, vuSize } from '../../src/modules/insert-rack';
import { premix } from './premix';
import { STRIP, pick } from './M457';

/** Makes the MASTER LEVEL knob of channel `channel`. Why: the face and the view (turn, wheel) need the same knob. */
export const masterKnob = (channel: 'a' | 'b', horizontalCentre: number): PanelKnob => ({
  kind: 'knob', key: `lv_${channel}`, label: `MASTER LEVEL ${channel.toUpperCase()}`, at: [horizontalCentre, 28], diameter: 12, minimum: -60, maximum: 10, step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: (level) => (level <= -60 ? 'OFF' : `${level > 0 ? '+' : ''}${level.toFixed(1)} dB`),
});

const [VU_WIDTH, VU_HEIGHT] = vuSize(STRIP); // The VU of the M466M / M467, always that size.

/** Makes the parts of the module of channel `channel`, top to bottom. */
const channelItems = (channel: 'a' | 'b'): PanelItem[] => {
  const horizontalCentre = STRIP / 2, letter = channel.toUpperCase();
  return [
    // The name screen is as wide as the UNITY INPUT screen (user, 2026-12-13: "always sticky east west").
    { kind: 'html', key: `name_${channel}`, at: [horizontalCentre, 124], width: 34 },
    // The VU on the left, and SW10 (MIX / EXTERNAL) next to it.
    { kind: 'vu', at: [horizontalCentre - 7, 116 - VU_HEIGHT / 2], width: VU_WIDTH, height: VU_HEIGHT, meter: `vu_${channel}` },
    { kind: 'push', key: `src_${channel}`, label: `CHANNEL ${letter}: the M457s' bus ${letter}`, at: [horizontalCentre + 11, 106], diameter: 7, colour: 'black', value: 0 },
    { kind: 'text', at: [horizontalCentre + 11, 99.8], text: 'MIX', size: 2.2 },
    { kind: 'push', key: `src_${channel}`, label: `CHANNEL ${letter}: the EXTERNAL input`, at: [horizontalCentre + 11, 88], diameter: 7, colour: 'black', value: 1 },
    { kind: 'text', at: [horizontalCentre + 11, 81.8], text: 'EXT', size: 2.2 },
    // The legend of the EXTERNAL input tells what it is (user, 2026-12-06: "this should be silk screen 'Unity Input'").
    { kind: 'text', at: [horizontalCentre, 57], text: 'UNITY INPUT', size: 2.1 },
    { kind: 'html', key: `ext_${channel}`, at: [horizontalCentre, 50], width: 34 },
    masterKnob(channel, horizontalCentre), { kind: 'text', at: [horizontalCentre, 12.5], text: 'MASTER LEVEL', size: 2.1 },
  ];
};
/** Makes the panel of channel `channel`. Why: each channel is its own module (user, 2026-12-06: "2 modules"). */
export const masterPanel = (channel: 'a' | 'b'): Panel => ({ width: STRIP, top: 128, bottom: 8, items: channelItems(channel) });

/** Draws the two modules of the M457A. Why: index.ts puts them after the M457s. */
export function masterModulesHtml(): string {
  const { a: firstChannel, b: secondChannel } = premix.state.master;
  const values = { src_a: firstChannel.source === 'ext' ? 1 : 0, src_b: secondChannel.source === 'ext' ? 1 : 0, lv_a: firstChannel.level_db, lv_b: secondChannel.level_db };
  const html = {
    ext_a: pick('data-pm-ext="a"', firstChannel.ext, firstChannel.ext_label, 'EXTERNAL A', '—'),
    ext_b: pick('data-pm-ext="b"', secondChannel.ext, secondChannel.ext_label, 'EXTERNAL B', '—'),
    name_a: '<span class="pm-bus-name" data-pm-bus-name="a" role="button" tabindex="0" title="Name channel A (the M457s\' A keys take it)"></span>',
    name_b: '<span class="pm-bus-name" data-pm-bus-name="b" role="button" tabindex="0" title="Name channel B (the M457s\' B keys take it)"></span>',
  };
  return (['a', 'b'] as const).map((channel) => `<div class="ir-slot pm-slot" data-rack-units="1">
    <section class="wbs-mod ir-mod pm-mod" data-pm="M457A" aria-label="M457A Pre-Mixer Master channel ${channel.toUpperCase()}" title="M457A Pre-Mixer Master (1975|8): the summing point, channel ${channel.toUpperCase()}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M457A</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id: 'M457A' }, masterPanel(channel), values, html)}</div>
      <div class="wbs-mod-does">MASTER</div>
    </section></div>`).join('');
}
