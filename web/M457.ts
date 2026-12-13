/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M457 4×2 Pre-Mixer (1975|8), set upright. The real module lies in a tray, with four channels across.
 * Each channel has a concentric SENSITIVITY / MIXER LEVEL knob and the A and B assign switches (user, 2026-12-06: "4
 * plus a summing point so that's 4 modules wide"). Here each channel is one module wide. Top to bottom:
 *
 *   INPUT n       A red input selector: the source, any MXL flow (user: "each needs a red input selector source").
 *   SENSITIVITY   The trim of the preamplifier, −15 … +15 dB (the manual: a 30 dB range).
 *   MIXER LEVEL   OFF … +10 dB (the manual: normally with 10 dB "in hand").
 *   signal lamp   On while the input has level.
 *   A · B         Assign the input to summing bus A, B or both.
 *
 * The two buses go to the summing point of the M457A. The TAP also transmits each bus (wbs-premix-m457-a …).
 *
 * Why a separate file: each module face has its own file. Used by: index.ts, M457A.ts (STRIP, esc, pick).
 */

import { maskingTape, tapeStore } from '../../src/modules/masking-tape';
import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { flowOptions } from '../../src/modules/flow-options';
import { premix, OWN, busName, type Mixer } from './premix';

/** The width of one module, mm. */
export const STRIP = 40.64;
/** The masking tapes below the sources of the inputs. The user can write, colour or draw on them (src/modules/masking-tape.ts of the XTM). */
export const tapes = tapeStore('xtm.premix');
/** Escapes text for HTML. */
export const esc = (v: unknown): string => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** Gives a level as text: OFF at the bottom, else ±x.x dB. */
const dB = (v: number) => (v <= -60 ? 'OFF' : `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`);

/** Makes the SENSITIVITY knob of input `n`. Why: the face and the view (turn, wheel) need the same knob. */
export const sensKnob = (n: number, cx: number): PanelKnob => ({
  kind: 'knob', key: `s${n}`, label: `SENSITIVITY ${n}`, at: [cx, 90], d: 10, min: -15, max: 15, step: 0.5, unit: 'dB',
  scale: [[-15, '-15'], [0, '0'], [15, '+15']], fmt: dB,
});
/** Makes the MIXER LEVEL knob of input `n`. Why: see `sensKnob`. */
export const levelKnob = (n: number, cx: number): PanelKnob => ({
  kind: 'knob', key: `l${n}`, label: `MIXER LEVEL ${n}`, at: [cx, 58], d: 13, min: -60, max: 10, step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: dB,
});

/** Makes the parts of the module of input `n`, top to bottom. */
const strip = (n: number, cx = STRIP / 2): PanelItem[] => {
  return [
    { kind: 'text', at: [cx, 122], s: `INPUT ${n}`, size: 2.3 },
    { kind: 'html', key: `in${n}`, at: [cx, 113], w: 34 },
    // A piece of masking tape below the source (user, 2026-12-07: "masking tape … after the red assignments").
    { kind: 'html', key: `tape${n}`, at: [cx, 102], w: 34 },
    sensKnob(n, cx), { kind: 'text', at: [cx, 77.5], s: 'SENSITIVITY', size: 2.1 },
    levelKnob(n, cx), { kind: 'text', at: [cx, 42.5], s: 'MIXER LEVEL', size: 2.1 },
    { kind: 'led', label: `input ${n} has level`, at: [cx, 35], colour: 'green', meter: `sig${n}` },
    { kind: 'push', key: `a${n}`, label: `INPUT ${n} to bus A`, at: [cx - 8, 22], d: 8, colour: 'white' },
    { kind: 'push', key: `b${n}`, label: `INPUT ${n} to bus B`, at: [cx + 8, 22], d: 8, colour: 'white' },
    // The names of the buses below their keys (the yellow names of the M457A: busName).
    { kind: 'html', key: `bus_a${n}`, at: [cx - 8, 14.5], w: 18 }, { kind: 'html', key: `bus_b${n}`, at: [cx + 8, 14.5], w: 18 },
  ];
};
/** Makes the panel of input `n`. Why: each input is its own module (user, 2026-12-06: "this should be 8 modules": two M457s, four inputs each). */
export const m457Panel = (n: number): Panel => ({ w: STRIP, top: 128, bottom: 8, items: strip(n) });

/** Draws a red input selector: any MXL flow but the outputs of the rack. `empty` is what the screen shows with no source (default "<name> —"). Why: the M457 inputs and the M457A EXTERNALs use it. */
export function pick(attrs: string, cur: string, label: string, name: string, empty = `${name} —`): string {
  // The options of the flows are made once and shared by all picks. A closed pick holds only the picked flow (XTM#65).
  const { attr, opts } = flowOptions('premix', (f) => OWN.includes(f.id), cur);
  const lost = cur && !racks.flows.some((f) => f.id === cur) ? `<option value="${esc(cur)}" selected>${esc(label || cur)}</option>` : '';
  return `<select class="ir-rx-pick"${attr} ${attrs} data-dm-cols="8" data-dm-rows="2" aria-label="${esc(`${name} source`)}"${premix.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${premix.online ? empty : 'no TAP'}</option>${lost}${opts}</select>`;
}

/** Draws the four modules of M457 `id`. Why: index.ts draws two M457s. */
export function m457Html(id: string): string {
  const m: Mixer = premix.mixer(id);
  const s: Record<string, number | boolean> = {};
  const html: Record<string, string> = {};
  m.inputs.forEach((i, k) => {
    const n = k + 1;
    Object.assign(s, { [`s${n}`]: i.sens_db, [`l${n}`]: i.level_db, [`a${n}`]: i.a, [`b${n}`]: i.b });
    html[`bus_a${n}`] = `<span class="pm-bus" data-pm-bus="a">${esc(busName('a'))}</span>`;
    html[`bus_b${n}`] = `<span class="pm-bus" data-pm-bus="b">${esc(busName('b'))}</span>`;
    html[`tape${n}`] = maskingTape(tapes, `${id}.${n}`, '', { cls: 'pm-tape' });
    html[`in${n}`] = pick(`data-pm-mixer="${id}" data-pm-input="${n}"`, i.flow, i.label, `INPUT ${n}`);
  });
  const nr = id.split('.')[1];
  return [1, 2, 3, 4].map((n) => `<div class="ir-slot pm-slot" data-rack-units="1">
    <section class="wbs-mod ir-mod pm-mod" data-pm="${id}" aria-label="${esc(`M457${nr ? ` #${nr}` : ''} input ${n}`)}" title="${esc(m.error || `M457 4×2 Pre-Mixer (1975|8), input ${n}: onto summing buses A and B`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M457</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id }, m457Panel(n), s, html)}</div>
      <div class="wbs-mod-does">${m.error && n === 1 ? `<span class="pm-err">${esc(m.error)}</span>` : 'PRE-MIXER'}</div>
    </section></div>`).join('');
}
