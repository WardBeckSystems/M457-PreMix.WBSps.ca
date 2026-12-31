/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M457 4×2 Pre-Mixer (1975|8), set upright. The real module lies in a tray, with four channels across.
 * Each channel has a concentric SENSITIVITY / MIXER LEVEL knob and the A and B assign switches (user, 2026-12-06: "4
 * plus a summing point so that's 4 modules wide"). Here it is one module four wide, its channels side by side. Top to bottom:
 *
 *   INPUT 1 … 4   A red input selector: the source, any MXL (Media eXchange Layer) flow (user: "each needs a red input
 *                 selector source").
 *   SEN · MIX     One dual knob: outside the trim of the preamplifier (SENSITIVITY, −15 … +15 decibels, the manual: a
 *                 30 decibel range), inside the MIXER LEVEL (OFF … +10 decibels, normally with 10 decibels "in hand").
 *   signal lamp   On while the input has level.
 *   A · B         Assign the input to summing bus A, B or both.
 *
 * The two buses go to the summing point of the M457A. The TAP also transmits each bus (wbs-premix-m457-a …).
 *
 * Why a separate file: each module face has its own file. Used by: index.ts, M457A.ts (STRIP, pick).
 */

import { maskingTape, tapeStore } from '../../src/modules/masking-tape';
import type { Panel, PanelItem, PanelKnob } from '../../src/modules/insert-rack';
import { panelHtml } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { flowOptions } from '../../src/modules/flow-options';
import { premix, OWN, busName, type Mixer } from './premix';
import { escapeMarkup } from '../../src/core/escape-markup';

/** The width of one module, millimetres. */
export const STRIP = 40.64;
/** The masking tapes below the sources of the inputs. The user can write, colour or draw on them (src/modules/masking-tape.ts of the XTM (Ward-Beck XTM console)). */
export const tapes = tapeStore('xtm.premix');
/** Gives a level as text: OFF at the bottom, else the signed decibels with one decimal. */
const decibelsText = (level: number) => (level <= -60 ? 'OFF' : `${level > 0 ? '+' : ''}${level.toFixed(1)} dB`);

/** Makes the SENSITIVITY knob of input `inputNumber`. Why: the face and the view (turn, wheel) need the same knob. */
export const sensitivityKnob = (inputNumber: number, horizontalCentre: number): PanelKnob => ({
  kind: 'knob', key: `s${inputNumber}`, label: `SENSITIVITY ${inputNumber}`, at: [horizontalCentre, 90], diameter: 10, minimum: -15, maximum: 15, step: 0.5, unit: 'dB',
  scale: [[-15, '-15'], [0, '0'], [15, '+15']], fmt: decibelsText,
});
/** Makes the MIXER LEVEL knob of input `inputNumber`. Why: see `sensitivityKnob`. */
export const levelKnob = (inputNumber: number, horizontalCentre: number): PanelKnob => ({
  kind: 'knob', key: `l${inputNumber}`, label: `MIXER LEVEL ${inputNumber}`, at: [horizontalCentre, 58], diameter: 13, minimum: -60, maximum: 10, step: 0.5, unit: 'dB',
  scale: [[-60, 'OFF'], [-20, '-20'], [0, '0'], [10, '+10']], fmt: decibelsText,
});

/**
 * Makes the parts of the strip of input `inputNumber`, top to bottom: the source, its tape, the dual knob (SENSITIVITY
 * outside, MIXER LEVEL inside), the signal lamp, then the keys A and B one over the other (user, 2026-12-24: "the M457
 * should be vertical and there are only 2 of them, I want 8").
 */
const strip = (inputNumber: number, channel: number, horizontalCentre = STRIP / 2): PanelItem[] => [
  { kind: 'text', at: [horizontalCentre, 123], text: `INPUT ${channel}`, size: 2.3 },
  { kind: 'html', key: `in${inputNumber}`, at: [horizontalCentre, 113], width: 34 },
  // A piece of masking tape below the source (user, 2026-12-07: "masking tape … after the red assignments").
  { kind: 'html', key: `tape${inputNumber}`, at: [horizontalCentre, 101], width: 34 },
  { kind: 'text', at: [horizontalCentre, 91], text: 'SEN · MIX', size: 2.3 },
  { ...sensitivityKnob(inputNumber, horizontalCentre), at: [horizontalCentre, 71], diameter: 24 },
  { ...levelKnob(inputNumber, horizontalCentre), at: [horizontalCentre, 71], diameter: 12, onRing: true, scale: [] },
  { kind: 'led', label: `input ${inputNumber} has level`, at: [horizontalCentre, 50], colour: 'green', meter: `sig${inputNumber}` },
  { kind: 'push', key: `a${inputNumber}`, label: `INPUT ${inputNumber} to bus A`, at: [horizontalCentre, 38], diameter: 10, colour: 'white' },
  // The names of the buses below their keys (the yellow names of the M457A: busName).
  { kind: 'html', key: `bus_a${inputNumber}`, at: [horizontalCentre, 30], width: 30 },
  { kind: 'push', key: `b${inputNumber}`, label: `INPUT ${inputNumber} to bus B`, at: [horizontalCentre, 20], diameter: 10, colour: 'white' },
  { kind: 'html', key: `bus_b${inputNumber}`, at: [horizontalCentre, 12], width: 30 },
];

/** Draws a red input selector: any MXL flow but the outputs of the rack. `empty` is what the screen shows with no source (default "<name> —"). Why: the M457 inputs and the M457A EXTERNALs use it. */
export function pick(attributes: string, current: string, label: string, name: string, empty = `${name} —`): string {
  // The options of the flows are made once and shared by all picks. A closed pick holds only the picked flow (XTM#65).
  const { attribute: selectAttributes, options: optionsHtml } = flowOptions('premix', (flow) => OWN.includes(flow.id), current);
  const lost = current && !racks.flows.some((flow) => flow.id === current) ? `<option value="${escapeMarkup(current)}" selected>${escapeMarkup(label || current)}</option>` : '';
  return `<select class="ir-rx-pick"${selectAttributes} ${attributes} data-dm-cols="8" data-dm-rows="2" aria-label="${escapeMarkup(`${name} source`)}"${premix.online ? '' : ' disabled title="Start the Ward-Beck Audio Tap: it does the mixing"'}><option value="">${premix.online ? empty : 'no TAP'}</option>${lost}${optionsHtml}</select>`;
}

/** Draws M457 `id`: one module four wide, its four inputs side by side. Why: index.ts draws two M457s, eight inputs. */
export function mixerModulesHtml(id: string): string {
  const mixer: Mixer = premix.mixer(id);
  const values: Record<string, number | boolean> = {};
  const html: Record<string, string> = {};
  mixer.inputs.forEach((input, inputIndex) => {
    const inputNumber = inputIndex + 1;
    Object.assign(values, { [`s${inputNumber}`]: input.sens_db, [`l${inputNumber}`]: input.level_db, [`a${inputNumber}`]: input.a, [`b${inputNumber}`]: input.b });
    html[`bus_a${inputNumber}`] = `<span class="pm-bus" data-pm-bus="a">${escapeMarkup(busName('a'))}</span>`;
    html[`bus_b${inputNumber}`] = `<span class="pm-bus" data-pm-bus="b">${escapeMarkup(busName('b'))}</span>`;
    html[`tape${inputNumber}`] = maskingTape(tapes, `${id}.${inputNumber}`, '', { className: 'pm-tape' });
    html[`in${inputNumber}`] = pick(`data-pm-mixer="${id}" data-pm-input="${inputNumber}"`, input.flow, input.label, `INPUT ${inputNumber}`);
  });
  const mixerNumber = id.split('.')[1], first = mixerNumber ? (Number(mixerNumber) - 1) * 4 : 0;
  // one module, its four inputs side by side (user, 2026-12-29: "these 4 modules need to be 1")
  const items = [1, 2, 3, 4].flatMap((inputNumber) => strip(inputNumber, first + inputNumber, (inputNumber - 0.5) * STRIP));
  const name = `M457 channels ${first + 1} to ${first + 4}`;
  return `<div class="ir-slot pm-slot" data-rack-units="4" style="--rack-units:4">
    <section class="wbs-mod ir-mod pm-mod" data-pm="${id}" aria-label="${escapeMarkup(name)}" title="${escapeMarkup(mixer.error || `M457 4×2 Pre-Mixer (1975|8), channels ${first + 1} to ${first + 4}: onto summing buses A and B`)}">
      <div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>M457</span></div>
      <div class="wbs-mod-grp ir-panel-grp${premix.online ? '' : ' ir-idle'}">${panelHtml({ id }, { width: 4 * STRIP, top: 128, bottom: 8, items }, values, html)}</div>
      <div class="wbs-mod-does">${mixer.error ? `<span class="pm-err">${escapeMarkup(mixer.error)}</span>` : 'PRE-MIXER'}</div>
    </section></div>`;
}
