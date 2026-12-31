/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd). */
/**
 * The face of the M450 Radio Mixer: an early radio console's channel, two modules wide.
 *
 * Two inputs, A and B, and an INPUT switch that picks which one the big knob works. The knob's level feeds M1, M2 or both, by two
 * switches. A PHONE key puts the picked input, before the knob, on the headphone output, so that it is heard without feeding M1 or M2.
 *
 * Why: the user, 2026-12-22: "the first bucket in mixer needs to be a new module. It is very simple. It is a big 2 module wide knob. It has an
 * input switch A and B like an early radio console. It needs 2 inputs. A big knob. It feeds M1 or M2 based on switches. Then there is a Phone Button".
 * The Tap side: SUB MODULE - PreMix.WBSps.ca/rust/src/radio.rs (/api/radiomix).
 *
 * Used by: radiomix.ts (RadioMixView).
 */

import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml } from '../../src/modules/insert-rack';
import { STRIP, pick } from './M457';
import { radio } from './radio';
import { escapeMarkup } from '../../src/core/escape-markup';

/** The big LEVEL knob. Why: the face and the view (turn, wheel) need the same knob. */
export const radioKnob: PanelKnob = {
  // A plain big knob (no wings: the key is not a gain word and there is no unit), its legends outside the skirt, no ticks (the legends mark the steps).
  kind: 'knob', key: 'main', label: 'LEVEL', at: [STRIP, 62], diameter: 40, minimum: -60, maximum: 10, step: 0.5, scaleRadius: 27, ticks: 1, cap: 'black',
  scale: [[-60, 'OFF'], [-50, '-50'], [-40, '-40'], [-30, '-30'], [-20, '-20'], [-10, '-10'], [0, '0'], [10, '+10']], fmt: (level) => (level <= -60 ? 'OFF' : `${level > 0 ? '+' : ''}${level.toFixed(1)} dB`),
};

/** The panel of the module: two strips wide. */
export const radioPanel = (): Panel => {
  const items: PanelItem[] = [
    { kind: 'text', at: [STRIP / 2, 122], text: 'INPUT A', size: 2.3 }, { kind: 'text', at: [STRIP * 1.5, 122], text: 'INPUT B', size: 2.3 },
    { kind: 'html', key: 'flow_a', at: [STRIP / 2, 113], width: 34 }, { kind: 'html', key: 'flow_b', at: [STRIP * 1.5, 113], width: 34 },
    // the INPUT switch: an interlocked pair, as an early radio console had
    { kind: 'push', key: 'input', label: 'INPUT A: the knob works input A', at: [STRIP / 2, 98], diameter: 9, colour: 'black', value: 0 },
    { kind: 'push', key: 'input', label: 'INPUT B: the knob works input B', at: [STRIP * 1.5, 98], diameter: 9, colour: 'black', value: 1 },
    { kind: 'text', at: [STRIP, 99], text: 'INPUT', size: 2.4 },
    { kind: 'text', at: [STRIP / 2, 90], text: 'A', size: 2.6 }, { kind: 'text', at: [STRIP * 1.5, 90], text: 'B', size: 2.6 },
    radioKnob, { kind: 'text', at: [STRIP, 33], text: 'LEVEL', size: 2.4 },
    { kind: 'push', key: 'm1', label: 'M1: feed output M1', at: [STRIP * 0.55, 20], diameter: 9, colour: 'white' },
    { kind: 'push', key: 'm2', label: 'M2: feed output M2', at: [STRIP * 1.45, 20], diameter: 9, colour: 'white' },
    { kind: 'text', at: [STRIP * 0.55, 12.5], text: 'M1', size: 2.4 }, { kind: 'text', at: [STRIP * 1.45, 12.5], text: 'M2', size: 2.4 },
    { kind: 'push', key: 'phone', label: 'PHONE: hear this input in the headphones, before the knob', at: [STRIP, 20], diameter: 9, colour: 'red' },
    { kind: 'text', at: [STRIP, 12.5], text: 'PHONE', size: 2.2 },
  ];
  return { width: STRIP * 2, top: 128, bottom: 8, items };
};

/** Draws the module (two strips wide, one section). Why: radiomix.ts puts it in the rack. */
export function radioModuleHtml(radioNumber: number): string {
  const state = radio.state(radioNumber);
  const values = { input: state.input === 'b' ? 1 : 0, main: state.level_db, m1: state.m1, m2: state.m2, phone: state.phone };
  const html = {
    flow_a: pick(`data-rm-flow="a" data-rm-n="${radioNumber}"`, state.flow_a, state.label_a, 'INPUT A', 'A —'),
    flow_b: pick(`data-rm-flow="b" data-rm-n="${radioNumber}"`, state.flow_b, state.label_b, 'INPUT B', 'B —'),
  };
  return `<div class="ir-slot pm-slot" data-rack-units="2" style="--rack-units:2">
    <section class="wbs-mod ir-mod pm-mod rm-mod" data-pm="M450" data-rm-n="${radioNumber}" data-card="Radio Mixer" aria-label="M450 Radio Mixer" title="${escapeMarkup(state.error || 'M450 Radio Mixer: two inputs, one big knob, M1 and M2 switches, a PHONE key')}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M450</span></div>
      <div class="wbs-mod-grp ir-panel-grp${radio.online ? '' : ' ir-idle'}">${panelHtml({ id: `M450.${radioNumber}` }, radioPanel(), values, html)}</div>
      <span class="rm-number" style="position:absolute;right:10px;top:22px;font:800 11px/1 ui-monospace,monospace;letter-spacing:.08em;color:var(--wbs-legend,#ea580c)" title="Radio mixer ${radioNumber} of 10">${radioNumber}</span>
      <div class="wbs-mod-does">${state.error ? `<span class="pm-err">${escapeMarkup(state.error)}</span>` : 'RADIO MIXER'}</div>
    </section></div>`;
}
