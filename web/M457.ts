/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M457 4×2 Pre-Mixer (1975|8), set upright. The real module lies in a tray, with four channels across.
 * Each channel has a concentric SENSITIVITY / MIXER LEVEL knob and the A and B assign switches (user, 2026-12-06: "4
 * plus a summing point so that's 4 modules wide"). Here each channel is one module wide. Top to bottom:
 *
 *   INPUT 1 … 4   A red input selector: the source, any MXL (Media eXchange Layer) flow (user: "each needs a red input
 *                 selector source").
 *   SENSITIVITY   The trim of the preamplifier, −15 … +15 decibels (the manual: a 30 decibel range).
 *   MIXER LEVEL   OFF … +10 decibels (the manual: normally with 10 decibels "in hand").
 *   signal lamp   On while the input has level.
 *   A · B         Assign the input to summing bus A, B or both.
 *
 * The two buses go to the summing point of the M457A. The TAP also transmits each bus (wbs-premix-m457-a …).
 *
 * Why a separate file: each module face has its own file. Used by: index.ts, M457A.ts (STRIP, escapeHtml, pick).
 */

import { maskingTape, tapeStore } from '../../src/modules/masking-tape';
import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { flowOptions } from '../../src/modules/flow-options';
import { premix, OWN, busName, type Mixer } from './premix';

/** The width of one module, millimetres. */
export const STRIP = 40.64;
/** The masking tapes below the sources of the inputs. The user can write, colour or draw on them (src/modules/masking-tape.ts of the XTM (Ward-Beck XTM console)). */
export const tapes = tapeStore('xtm.premix');
/** Escapes text for HTML (HyperText Markup Language). */
export const escapeHtml = (value: unknown): string =>
  String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));
/** Gives a level as text: OFF at the bottom, else the signed decibels with one decimal. */
const decibelsText = (level: number) => (level <= -60 ? 'OFF' : `${level > 0 ? '+' : ''}${level.toFixed(1)} dB`);

/** Makes the SENSITIVITY knob of input `inputNumber`. Why: the face and the view (turn, wheel) need the same knob. */
export const sensitivityKnob = (inputNumber: number, horizontalCentre: number): PanelKnob => ({
  kind: 'knob', key: `s${inputNumber}`, label: `SENSITIVITY ${inputNumber}`, at: [horizontalCentre, 90], d: 10, min: -15, max: 15, step: 0.5, unit: 'dB',
  scale: [[-15, '-15'], [0, '0'], [15, '+15']], fmt: decibelsText,
});
/** Makes the MIXER LEVEL knob of input `inputNumber`. Why: see `sensitivityKnob`. */
export const levelKnob = (inputNumber: number, horizontalCentre: number): PanelKnob => ({
  kind: 'knob', key: `l${inputNumber}`, label: `MIXER LEVEL ${inputNumber}`, at: [horizontalCentre, 58], d: 13, min: -60, max: 10, step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: decibelsText,
});

/** Makes the parts of the module of input `inputNumber`, top to bottom. */
const strip = (inputNumber: number, horizontalCentre = STRIP / 2): PanelItem[] => {
  return [
    { kind: 'text', at: [horizontalCentre, 122], s: `INPUT ${inputNumber}`, size: 2.3 },
    { kind: 'html', key: `in${inputNumber}`, at: [horizontalCentre, 113], w: 34 },
    // A piece of masking tape below the source (user, 2026-12-07: "masking tape … after the red assignments").
    { kind: 'html', key: `tape${inputNumber}`, at: [horizontalCentre, 102], w: 34 },
    sensitivityKnob(inputNumber, horizontalCentre), { kind: 'text', at: [horizontalCentre, 77.5], s: 'SENSITIVITY', size: 2.1 },
    levelKnob(inputNumber, horizontalCentre), { kind: 'text', at: [horizontalCentre, 42.5], s: 'MIXER LEVEL', size: 2.1 },
    { kind: 'led', label: `input ${inputNumber} has level`, at: [horizontalCentre, 35], colour: 'green', meter: `sig${inputNumber}` },
    { kind: 'push', key: `a${inputNumber}`, label: `INPUT ${inputNumber} to bus A`, at: [horizontalCentre - 8, 22], d: 8, colour: 'white' },
    { kind: 'push', key: `b${inputNumber}`, label: `INPUT ${inputNumber} to bus B`, at: [horizontalCentre + 8, 22], d: 8, colour: 'white' },
    // The names of the buses below their keys (the yellow names of the M457A: busName).
    { kind: 'html', key: `bus_a${inputNumber}`, at: [horizontalCentre - 8, 14.5], w: 18 }, { kind: 'html', key: `bus_b${inputNumber}`, at: [horizontalCentre + 8, 14.5], w: 18 },
  ];
};
/** Makes the panel of input `inputNumber`. Why: each input is its own module (user, 2026-12-06: "this should be 8 modules": two M457s, four inputs each). */
export const inputPanel = (inputNumber: number): Panel => ({ w: STRIP, top: 128, bottom: 8, items: strip(inputNumber) });

/**
 * The faces of the M457s that are pushed open: each shows its four inputs as four modules. Why: closed, an M457 is the
 * real module (user, 2026-12-23: "pushinf the M457 exposes the" four).
 */
export const openMixers = new Set<string>();

/**
 * The panel of a closed M457, as the real module in the archive: the channels 4 to 1 across, each with a dual knob
 * (SENSITIVITY outside, MIXER LEVEL inside) and the keys B and A. Two M457s: eight dual knobs and sixteen keys.
 */
export const facePanel: Panel = { w: 4 * STRIP, top: 128, bottom: 8, items: [4, 3, 2, 1].flatMap((inputNumber, position): PanelItem[] => {
  const horizontalCentre = (position + 0.5) * STRIP;
  return [
    { kind: 'text', at: [horizontalCentre, 108], s: String(inputNumber), size: 4 },
    { kind: 'text', at: [horizontalCentre, 98], s: 'SEN · MIX', size: 2.3 },
    { ...sensitivityKnob(inputNumber, horizontalCentre), at: [horizontalCentre, 76], d: 22 },
    { ...levelKnob(inputNumber, horizontalCentre), at: [horizontalCentre, 76], d: 11, onRing: true, scale: [] },
    { kind: 'led', label: `input ${inputNumber} has level`, at: [horizontalCentre, 52], colour: 'green', meter: `sig${inputNumber}` },
    { kind: 'push', key: `b${inputNumber}`, label: `INPUT ${inputNumber} to bus B`, at: [horizontalCentre - 8, 34], d: 10, colour: 'white' },
    { kind: 'push', key: `a${inputNumber}`, label: `INPUT ${inputNumber} to bus A`, at: [horizontalCentre + 8, 34], d: 10, colour: 'white' },
    { kind: 'text', at: [horizontalCentre - 8, 24], s: 'B', size: 3 }, { kind: 'text', at: [horizontalCentre + 8, 24], s: 'A', size: 3 },
  ];
}) };

/** Draws a red input selector: any MXL flow but the outputs of the rack. `empty` is what the screen shows with no source (default "<name> —"). Why: the M457 inputs and the M457A EXTERNALs use it. */
export function pick(attributes: string, current: string, label: string, name: string, empty = `${name} —`): string {
  // The options of the flows are made once and shared by all picks. A closed pick holds only the picked flow (XTM#65).
  const { attribute: selectAttributes, options: optionsHtml } = flowOptions('premix', (flow) => OWN.includes(flow.id), current);
  const lost = current && !racks.flows.some((flow) => flow.id === current) ? `<option value="${escapeHtml(current)}" selected>${escapeHtml(label || current)}</option>` : '';
  return `<select class="ir-rx-pick"${selectAttributes} ${attributes} data-dm-cols="8" data-dm-rows="2" aria-label="${escapeHtml(`${name} source`)}"${premix.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${premix.online ? empty : 'no TAP'}</option>${lost}${optionsHtml}</select>`;
}

/** Draws M457 `id`: the real module, or, pushed open, its four inputs. Why: index.ts draws two M457s. */
export function mixerModulesHtml(id: string): string {
  const mixer: Mixer = premix.mixer(id);
  const values: Record<string, number | boolean> = {};
  const html: Record<string, string> = {};
  mixer.inputs.forEach((input, inputIndex) => {
    const inputNumber = inputIndex + 1;
    Object.assign(values, { [`s${inputNumber}`]: input.sens_db, [`l${inputNumber}`]: input.level_db, [`a${inputNumber}`]: input.a, [`b${inputNumber}`]: input.b });
    html[`bus_a${inputNumber}`] = `<span class="pm-bus" data-pm-bus="a">${escapeHtml(busName('a'))}</span>`;
    html[`bus_b${inputNumber}`] = `<span class="pm-bus" data-pm-bus="b">${escapeHtml(busName('b'))}</span>`;
    html[`tape${inputNumber}`] = maskingTape(tapes, `${id}.${inputNumber}`, '', { cls: 'pm-tape' });
    html[`in${inputNumber}`] = pick(`data-pm-mixer="${id}" data-pm-input="${inputNumber}"`, input.flow, input.label, `INPUT ${inputNumber}`);
  });
  const mixerNumber = id.split('.')[1];
  if (!openMixers.has(id)) return `<div class="ir-slot pm-slot" data-rack-units="4" style="--rack-units:4">
    <section class="wbs-mod ir-mod pm-mod pm-face" data-rack-units="4" style="--rack-units:4" data-pm="${id}" aria-label="${escapeHtml(`M457${mixerNumber ? ` #${mixerNumber}` : ''}`)}" title="${escapeHtml(mixer.error || 'M457 4×2 Pre-Mixer (1975|8). Push the module to see its four inputs.')}">
      <div class="wbs-mod-top" data-pm-open="${id}" role="button" tabindex="0" aria-expanded="false"><span>WBS</span><i class="wbs-screw"></i><span>M457</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id }, facePanel, values, html)}</div>
      <div class="wbs-mod-does">${mixer.error ? `<span class="pm-err">${escapeHtml(mixer.error)}</span>` : 'PRE-MIXER'}</div>
    </section></div>`;
  return [1, 2, 3, 4].map((inputNumber) => `<div class="ir-slot pm-slot" data-rack-units="1">
    <section class="wbs-mod ir-mod pm-mod" data-pm="${id}" aria-label="${escapeHtml(`M457${mixerNumber ? ` #${mixerNumber}` : ''} input ${inputNumber}`)}" title="${escapeHtml(mixer.error || `M457 4×2 Pre-Mixer (1975|8), input ${inputNumber}: onto summing buses A and B`)}">
      <div class="wbs-mod-top" data-pm-open="${id}" role="button" tabindex="0" aria-expanded="true"><span>WBS</span><i class="wbs-screw"></i><span>M457</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id }, inputPanel(inputNumber), values, html)}</div>
      <div class="wbs-mod-does">${mixer.error && inputNumber === 1 ? `<span class="pm-err">${escapeHtml(mixer.error)}</span>` : 'PRE-MIXER'}</div>
    </section></div>`).join('');
}
