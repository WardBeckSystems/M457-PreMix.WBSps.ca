/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The PRE-MIX rack in MIX: two M457 4×2 pre-mixers (four modules wide each) and the M457A master, their summing
 * point (two modules wide). Ten modules, one rack.
 *
 * M457.ts and M457A.ts are the faces. premix.ts is the client of the TAP (PreMix.WBSps.ca/rust → /api/premix).
 * Without the TAP, the modules are dim.
 *
 * Why: the user asked for it (user, 2026-12-06: "in the mixer tab I would like a rack of M457 Pre-Mixer Module", "4
 * plus a summing point so that's 4 modules wide", "each needs a red input selector source").
 *
 * Used by: src/app.ts (PremixView).
 */

import { patchRack } from '../../src/modules/rack-patch';
import { installKnobDefs, toT, fromT, moveVane, fitVus, type PanelKnob } from '../../src/modules/insert-rack';
import { knobDragT, wheelT } from '../../src/modules/knob-drag';
import { racks } from '../../src/audio/engine/racks';
import { shownFrames, drawWhenShown } from '../../src/modules/visible-loop';
import { premix, MIXERS, busName, setBusName, BUS_NAMES, type Bus, type MixerId } from './premix';
import { setDotName } from '../../src/views/xtm/lib/dot-name';
import { openDotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';
import { mixerModulesHtml, sensitivityKnob, levelKnob, tapes, openMixers } from './M457';
import { editTape, tapeBusy } from '../../src/modules/masking-tape';
import { masterModulesHtml, masterKnob } from './M457A';

/** Gives the knob of a panel key, its value now, and the function that sends a new value. Why: drag and wheel work the same on each knob. */
function knobOf(id: string, key: string): { knob: PanelKnob; now: number; send: (value: number) => void } | null {
  const inputMatch = /^([sl])(\d)$/.exec(key), masterMatch = /^lv_([ab])$/.exec(key);
  if (inputMatch && id !== 'M457A') {
    const inputNumber = +inputMatch[2], input = premix.mixer(id).inputs[inputNumber - 1];
    const knob = inputMatch[1] === 's' ? sensitivityKnob(inputNumber, 0) : levelKnob(inputNumber, 0);
    const field = inputMatch[1] === 's' ? 'sens_db' : 'level_db';
    return { knob, now: input[field], send: (value) => premix.set({ id: id as MixerId, input: inputNumber, [field]: value }) };
  }
  if (masterMatch && id === 'M457A') {
    const channel = masterMatch[1] as 'a' | 'b';
    return { knob: masterKnob(channel, 0), now: premix.state.master[channel].level_db, send: (value) => premix.set({ id, ch: channel, level_db: value }) };
  }
  return null;
}

/** The PRE-MIX view: draws the rack, handles the knobs, keys, picks, names and tapes, and paints the lamps and VUs. Why: src/app.ts builds each view through one class with `build()`. */
export class PremixView {
  private dragging = false;
  private stamp = -1;
  constructor(private element: HTMLElement) {}

  /** Draws the rack and adds the listeners and the frame loop. */
  build(): this {
    installKnobDefs();
    premix.onChange(() => this.render());
    premix.watch(this.element);
    racks.onChange(drawWhenShown(this.element, () => this.render())); // The flows that the selectors offer.
    racks.watch(this.element);
    this.render();
    this.element.addEventListener('change', (changeEvent) => {
      const select = (changeEvent.target as HTMLElement).closest<HTMLSelectElement>('select[data-pm-input], select[data-pm-ext]');
      if (!select) return;
      if (select.dataset.pmExt) premix.set({ id: 'M457A', ch: select.dataset.pmExt as Bus, ext: select.value, ...(select.value ? { source: 'ext' } : {}) });
      else premix.set({ id: select.dataset.pmMixer as MixerId, input: +select.dataset.pmInput!, flow: select.value });
    });
    this.element.addEventListener('click', (clickEvent) => {
      const tape = (clickEvent.target as HTMLElement).closest<HTMLElement>('.pm-tape[data-mtape]');
      if (tape) { clickEvent.stopPropagation(); editTape(tape, tapes, () => this.render(), 16); return; }
      const nameScreen = (clickEvent.target as HTMLElement).closest<HTMLElement>('[data-pm-bus-name]');
      if (nameScreen) {
        const bus = nameScreen.dataset.pmBusName as 'a' | 'b';
        openDotKeyboard({
          title: `CHANNEL ${bus.toUpperCase()} NAME`, value: BUS_NAMES[bus] ?? '', max: 8, words: Object.values(BUS_NAMES),
          done: (name) => {
            setBusName(bus, name);
            this.element.querySelectorAll<HTMLElement>(`[data-pm-bus-name="${bus}"]`).forEach((screen) => setDotName(screen, busName(bus), 8, 'yellow'));
            this.element.querySelectorAll<HTMLElement>(`[data-pm-bus="${bus}"]`).forEach((label) => { label.textContent = busName(bus); });
          },
        });
        return;
      }
      // A push of the module itself (its top, or the plate of a closed one) opens it to its four inputs, and closes it.
      const target = clickEvent.target as HTMLElement;
      const pushed = target.closest<HTMLElement>('[data-pm-open]')?.dataset.pmOpen
        ?? (target.closest('button, select, .ir-knob') ? undefined : target.closest<HTMLElement>('.pm-face')?.dataset.pm);
      if (pushed) { if (!openMixers.delete(pushed)) openMixers.add(pushed); this.render(); return; }
      const button = target.closest<HTMLElement>('button[data-ir-mod]');
      if (!button || !premix.online) return;
      const id = button.dataset.irMod!, key = button.dataset.irKey!;
      const assignMatch = /^([ab])(\d)$/.exec(key), sourceMatch = /^src_([ab])$/.exec(key);
      if (assignMatch) {
        const inputNumber = +assignMatch[2], input = premix.mixer(id).inputs[inputNumber - 1];
        premix.set({ id: id as MixerId, input: inputNumber, [assignMatch[1]]: !input[assignMatch[1] as Bus] });
      } else if (sourceMatch) premix.set({ id: 'M457A', ch: sourceMatch[1] as Bus, source: button.dataset.irVal === '1' ? 'ext' : 'mix' });
      this.render();
    });
    this.element.addEventListener('keydown', (keyboardEvent) => {
      const top = (keyboardEvent.target as HTMLElement).closest<HTMLElement>('[data-pm-open]');
      if (top && (keyboardEvent.key === 'Enter' || keyboardEvent.key === ' ')) { keyboardEvent.preventDefault(); top.click(); }
    });
    this.element.addEventListener('pointerdown', (pointerEvent) => this.drag(pointerEvent));
    this.element.addEventListener('wheel', (wheelEvent) => this.wheel(wheelEvent), { passive: false });
    shownFrames(this.element, () => this.paint());
    return this;
  }

  /** Draws the rack again, but not while a tape or a knob is in use. */
  private render(): void {
    if (tapeBusy(this.element)) return;
    if (this.dragging) return;
    // Only the modules that changed are drawn again (src/modules/rack-patch.ts).
    patchRack(this.element, `<div class="wbs-bay ir-bay pm-bay">${MIXERS.map(mixerModulesHtml).join('')}${masterModulesHtml()}</div>`);
    this.element.querySelectorAll<HTMLElement>('[data-pm-bus-name]').forEach((screen) => setDotName(screen, busName(screen.dataset.pmBusName as 'a' | 'b'), 8, 'yellow'));
    fitVus(this.element); // The size of the M466M / M467 VU (volume unit meter) on this module.
    this.stamp = -1;
  }

  /** Turns a knob to place `travel` (0 … 1), sends it, and turns the knob at once. */
  private turn(knob: HTMLElement, travel: number): void {
    const found = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!found) return;
    const value = fromT(found.knob, Math.max(0, Math.min(1, travel)));
    if (value === found.now) return;
    found.send(value);
    knob.querySelectorAll('.ir-rot').forEach((rotor) => rotor.setAttribute('transform', `rotate(${(-150 + 300 * toT(found.knob, value)).toFixed(1)})`));
    knob.title = `${found.knob.label} ${found.knob.fmt!(value)}`;
  }

  /** Turns a knob by the drag law (src/modules/knob-drag.ts). */
  private drag(pointerEvent: PointerEvent): void {
    const knob = (pointerEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !premix.online) return;
    const found = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!found) return;
    this.dragging = true;
    knobDragT(pointerEvent, knob, found.knob, toT(found.knob, found.now), (travel) => this.turn(knob, travel), () => { this.dragging = false; this.render(); });
  }

  /** Turns a knob by the wheel: 1 % a notch, or a step. */
  private wheel(wheelEvent: WheelEvent): void {
    const knob = (wheelEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !premix.online) return;
    const found = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!found) return;
    wheelEvent.preventDefault();
    const travelChange = wheelT(wheelEvent, found.knob);
    if (travelChange) this.turn(knob, toT(found.knob, found.now) + travelChange);
  }

  /** Paints the signal lamps after a new answer of the TAP, and the VUs at each frame while they move. Why: the frame loop calls it while the rack shows. */
  private paint(): void {
    const fresh = premix.stamp !== this.stamp;
    this.stamp = premix.stamp;
    if (fresh) {
      for (const id of MIXERS) {
        premix.mixer(id).inputs.forEach((input, inputIndex) => {
          const lit = premix.online && Math.max(-120, ...input.dbfs) > -50;
          this.element.querySelector(`[data-pm="${id}"] [data-ir-lamp="sig${inputIndex + 1}"]`)?.classList.toggle('lit', lit);
        });
      }
    }
    for (const channel of ['a', 'b'] as const) {
      const needle = this.element.querySelector(`[data-pm="M457A"] [data-ir-vu="vu_${channel}"] .ir-vu-needle`);
      const peaks = premix.state.master[channel].dbfs;
      // 0 VU is −20 dBFS (decibels relative to Full Scale) of the console.
      if (needle) moveVane(needle, premix.online && peaks.length ? Math.max(...peaks) + 20 : -30);
    }
  }
}
