/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M457A Pre-Mixer Master (1975|8), the summing point: two identical channels, A and B.
 *
 * Each channel adds the buses of the M457s with its name (MIX), or takes a 600 Ω EXTERNAL input (SW10: here an
 * interlocked MIX / EXT pair and a red input selector for EXTERNAL). Then comes its MASTER LEVEL, and a VU on the
 * output. The TAP transmits wbs-premix-master-a / -b.
 *
 * Why a separate file: each module face has its own file. Used by: index.ts.
 */

import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml, vuSize } from '../../src/modules/insert-rack';
import { premix } from './premix';
import { STRIP, esc, pick } from './M457';

/** Makes the MASTER LEVEL knob of channel `ch`. Why: the face and the view (turn, wheel) need the same knob. */
export const masterKnob = (ch: 'a' | 'b', cx: number): PanelKnob => ({
  kind: 'knob', key: `lv_${ch}`, label: `MASTER LEVEL ${ch.toUpperCase()}`, at: [cx, 28], d: 12, min: -60, max: 10, step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: (v) => (v <= -60 ? 'OFF' : `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`),
});

const [VW, VH] = vuSize(STRIP); // The VU of the M466M / M467, always that size.

/** Makes the parts of the module of channel `ch`, top to bottom. */
const channel = (ch: 'a' | 'b'): PanelItem[] => {
  const cx = STRIP / 2, C = ch.toUpperCase();
  return [
    // The name screen is as wide as the UNITY INPUT screen (user, 2026-12-13: "always sticky east west").
    { kind: 'html', key: `name_${ch}`, at: [cx, 124], w: 34 },
    // The VU on the left, and SW10 (MIX / EXT) next to it.
    { kind: 'vu', at: [cx - 7, 116 - VH / 2], w: VW, h: VH, meter: `vu_${ch}` },
    { kind: 'push', key: `src_${ch}`, label: `CHANNEL ${C}: the M457s' bus ${C}`, at: [cx + 11, 106], d: 7, colour: 'black', value: 0 },
    { kind: 'text', at: [cx + 11, 99.8], s: 'MIX', size: 2.2 },
    { kind: 'push', key: `src_${ch}`, label: `CHANNEL ${C}: the EXTERNAL input`, at: [cx + 11, 88], d: 7, colour: 'black', value: 1 },
    { kind: 'text', at: [cx + 11, 81.8], s: 'EXT', size: 2.2 },
    // The legend of the EXTERNAL input tells what it is (user, 2026-12-06: "this should be silk screen 'Unity Input'").
    { kind: 'text', at: [cx, 57], s: 'UNITY INPUT', size: 2.1 },
    { kind: 'html', key: `ext_${ch}`, at: [cx, 50], w: 34 },
    masterKnob(ch, cx), { kind: 'text', at: [cx, 12.5], s: 'MASTER LEVEL', size: 2.1 },
  ];
};
/** Makes the panel of channel `ch`. Why: each channel is its own module (user, 2026-12-06: "2 modules"). */
export const m457aPanel = (ch: 'a' | 'b'): Panel => ({ w: STRIP, top: 128, bottom: 8, items: channel(ch) });

/** Draws the two modules of the M457A. Why: index.ts puts them after the M457s. */
export function m457aHtml(): string {
  const { a, b } = premix.s.master;
  const s = { src_a: a.source === 'ext' ? 1 : 0, src_b: b.source === 'ext' ? 1 : 0, lv_a: a.level_db, lv_b: b.level_db };
  const html = {
    ext_a: pick('data-pm-ext="a"', a.ext, a.ext_label, 'EXTERNAL A', '—'),
    ext_b: pick('data-pm-ext="b"', b.ext, b.ext_label, 'EXTERNAL B', '—'),
    name_a: '<span class="pm-bus-name" data-pm-bus-name="a" role="button" tabindex="0" title="Name channel A (the M457s\' A keys take it)"></span>',
    name_b: '<span class="pm-bus-name" data-pm-bus-name="b" role="button" tabindex="0" title="Name channel B (the M457s\' B keys take it)"></span>',
  };
  return (['a', 'b'] as const).map((ch) => `<div class="ir-slot pm-slot" data-rack-units="1">
    <section class="wbs-mod ir-mod pm-mod" data-pm="M457A" aria-label="M457A Pre-Mixer Master channel ${ch.toUpperCase()}" title="M457A Pre-Mixer Master (1975|8): the summing point, channel ${ch.toUpperCase()}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M457A</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id: 'M457A' }, m457aPanel(ch), s, html)}</div>
      <div class="wbs-mod-does">MASTER</div>
    </section></div>`).join('');
}
