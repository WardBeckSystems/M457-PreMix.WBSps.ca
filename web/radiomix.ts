/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd). */
/**
 * The view of the M450 Radio Mixer, the first of the MIXERS bucket (user, 2026-12-22): draws the module, turns its big knob (drag and
 * wheel) and sends its switches. The Tap side is SUB MODULE - PreMix.WBSps.ca/rust/src/radio.rs.
 *
 * Used by: src/app.ts (RadioMixView).
 */
import { patchRack } from '../../src/modules/rack-patch';
import { installKnobDefs, toT, fromT } from '../../src/modules/insert-rack';
import { knobDragTravel, wheelTravel } from '../../src/modules/knob-drag';
import { racks } from '../../src/audio/engine/racks';
import { drawWhenShown } from '../../src/modules/visible-loop';
import { radio } from './radio';
import { radioKnob, radioModuleHtml } from './M450';
import { RADIO_COUNT } from './radio';

export class RadioMixView {
  private dragging = false;
  constructor(private element: HTMLElement) {}

  build(): this {
    installKnobDefs();
    radio.onChange(() => this.render());
    radio.watch(this.element);
    racks.onChange(drawWhenShown(this.element, () => this.render())); // the flows that the pickers offer
    racks.watch(this.element);
    this.element.dataset.rackAlign = 'centre';
    this.render();
    this.element.addEventListener('change', (changeEvent) => {
      const select = (changeEvent.target as HTMLElement).closest<HTMLSelectElement>('select[data-rm-flow]');
      if (select) radio.set(Number(select.dataset.rmN), select.dataset.rmFlow === 'a' ? { flow_a: select.value } : { flow_b: select.value });
    });
    this.element.addEventListener('click', (clickEvent) => {
      const button = (clickEvent.target as HTMLElement).closest<HTMLElement>('button[data-ir-mod]');
      if (!button || !radio.online) return;
      const radioNumber = Number(button.closest<HTMLElement>('[data-rm-n]')?.dataset.rmN ?? 1), key = button.dataset.irKey!;
      if (key === 'input') radio.set(radioNumber, { input: button.dataset.irVal === '1' ? 'b' : 'a' });
      else if (key === 'm1' || key === 'm2' || key === 'phone') radio.set(radioNumber, { [key]: !radio.state(radioNumber)[key] });
      this.render();
    });
    this.element.addEventListener('pointerdown', (pointerEvent) => {
      const knob = (pointerEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
      if (!knob || !radio.online) return;
      this.dragging = true;
      const radioNumber = Number(knob.closest<HTMLElement>('[data-rm-n]')?.dataset.rmN ?? 1);
      knobDragTravel(pointerEvent, knob, radioKnob, toT(radioKnob, radio.state(radioNumber).level_db), (travel) => this.turn(radioNumber, knob, travel), () => { this.dragging = false; this.render(); });
    });
    this.element.addEventListener('wheel', (wheelEvent) => {
      const knob = (wheelEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
      if (!knob || !radio.online) return;
      wheelEvent.preventDefault();
      const radioNumber = Number(knob.closest<HTMLElement>('[data-rm-n]')?.dataset.rmN ?? 1), change = wheelTravel(wheelEvent, radioKnob);
      if (change) this.turn(radioNumber, knob, toT(radioKnob, radio.state(radioNumber).level_db) + change);
    }, { passive: false });
    return this;
  }

  private render(): void {
    if (this.dragging) return;
    patchRack(this.element, `<div class="wbs-bay ir-bay pm-bay">${Array.from({ length: RADIO_COUNT }, (_, index) => radioModuleHtml(index + 1)).join('')}</div>`);
  }

  /** Turns the knob to place `travel` (0 ... 1), sends it, and turns the picture at once. */
  private turn(radioNumber: number, knob: HTMLElement, travel: number): void {
    const value = fromT(radioKnob, Math.max(0, Math.min(1, travel)));
    if (value === radio.state(radioNumber).level_db) return;
    radio.set(radioNumber, { level_db: value });
    knob.querySelectorAll('.ir-rot').forEach((rotor) => rotor.setAttribute('transform', `rotate(${(-150 + 300 * toT(radioKnob, value)).toFixed(1)})`));
    knob.title = `LEVEL ${radioKnob.fmt!(value)}`;
  }
}
