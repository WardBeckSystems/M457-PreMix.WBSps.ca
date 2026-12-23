/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd). */
/**
 * The view of the M450 Radio Mixer, the first of the MIXERS bucket (user, 2026-12-22): draws the module, turns its big knob (drag and
 * wheel) and sends its switches. The Tap side is PreMix.WBSps.ca/rust/src/radio.rs.
 *
 * Used by: src/app.ts (RadioMixView).
 */
import { patchRack } from '../../src/modules/rack-patch';
import { installKnobDefs, toT, fromT } from '../../src/modules/insert-rack';
import { knobDragT, wheelT } from '../../src/modules/knob-drag';
import { racks } from '../../src/audio/engine/racks';
import { drawWhenShown } from '../../src/modules/visible-loop';
import { radio } from './radio';
import { radioKnob, radioModuleHtml } from './M450';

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
      if (select) radio.set(select.dataset.rmFlow === 'a' ? { flow_a: select.value } : { flow_b: select.value });
    });
    this.element.addEventListener('click', (clickEvent) => {
      const button = (clickEvent.target as HTMLElement).closest<HTMLElement>('button[data-ir-mod]');
      if (!button || !radio.online) return;
      const key = button.dataset.irKey!;
      if (key === 'input') radio.set({ input: button.dataset.irVal === '1' ? 'b' : 'a' });
      else if (key === 'm1' || key === 'm2' || key === 'phone') radio.set({ [key]: !radio.state[key] });
      this.render();
    });
    this.element.addEventListener('pointerdown', (pointerEvent) => {
      const knob = (pointerEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
      if (!knob || !radio.online) return;
      this.dragging = true;
      knobDragT(pointerEvent, knob, radioKnob, toT(radioKnob, radio.state.level_db), (travel) => this.turn(knob, travel), () => { this.dragging = false; this.render(); });
    });
    this.element.addEventListener('wheel', (wheelEvent) => {
      const knob = (wheelEvent.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
      if (!knob || !radio.online) return;
      wheelEvent.preventDefault();
      const change = wheelT(wheelEvent, radioKnob);
      if (change) this.turn(knob, toT(radioKnob, radio.state.level_db) + change);
    }, { passive: false });
    return this;
  }

  private render(): void {
    if (this.dragging) return;
    patchRack(this.element, `<div class="wbs-bay ir-bay pm-bay">${radioModuleHtml()}</div>`);
  }

  /** Turns the knob to place `travel` (0 ... 1), sends it, and turns the picture at once. */
  private turn(knob: HTMLElement, travel: number): void {
    const value = fromT(radioKnob, Math.max(0, Math.min(1, travel)));
    if (value === radio.state.level_db) return;
    radio.set({ level_db: value });
    knob.querySelectorAll('.ir-rot').forEach((rotor) => rotor.setAttribute('transform', `rotate(${(-150 + 300 * toT(radioKnob, value)).toFixed(1)})`));
    knob.title = `LEVEL ${radioKnob.fmt!(value)}`;
  }
}
