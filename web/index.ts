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
 * Used by: src/app.ts (PreMixView).
 */

import { patchRack } from '../../src/modules/rack-patch';
import { installKnobDefs, toT, fromT, moveVane, fitVus, type PanelKnob } from '../../src/modules/insert-rack';
import { racks } from '../../src/audio/engine/racks';
import { shownFrames, drawWhenShown } from '../../src/modules/visible-loop';
import { premix, MIXERS, busName, setBusName, BUS_NAMES, type Bus, type MixerId } from './premix';
import { setDotName } from '../../src/views/xtm/lib/dot-name';
import { openDotKeyboard } from '../../src/views/xtm/lib/dot-keyboard';
import { m457Html, sensKnob, levelKnob, tapes } from './M457';
import { editTape, tapeBusy } from '../../src/modules/masking-tape';
import { m457aHtml, masterKnob } from './M457A';

/** Gives the knob of a panel key, its value now, and the function that sends a new value. Why: drag and wheel work the same on each knob. */
function knobOf(id: string, key: string): { k: PanelKnob; now: number; send: (v: number) => void } | null {
  const m = /^([sl])(\d)$/.exec(key), mm = /^lv_([ab])$/.exec(key);
  if (m && id !== 'M457A') {
    const n = +m[2], inp = premix.mixer(id).inputs[n - 1];
    const k = m[1] === 's' ? sensKnob(n, 0) : levelKnob(n, 0);
    const field = m[1] === 's' ? 'sens_db' : 'level_db';
    return { k, now: inp[field], send: (v) => premix.set({ id: id as MixerId, input: n, [field]: v }) };
  }
  if (mm && id === 'M457A') {
    const ch = mm[1] as 'a' | 'b';
    return { k: masterKnob(ch, 0), now: premix.s.master[ch].level_db, send: (v) => premix.set({ id, ch, level_db: v }) };
  }
  return null;
}

/** The PRE-MIX view: draws the rack, handles the knobs, keys, picks, names and tapes, and paints the lamps and VUs. Why: src/app.ts builds each view through one class with `build()`. */
export class PreMixView {
  private dragging = false;
  private stamp = -1;
  constructor(private el: HTMLElement) {}

  /** Draws the rack and adds the listeners and the frame loop. */
  build(): this {
    installKnobDefs();
    premix.onChange(() => this.render());
    premix.watch(this.el);
    racks.onChange(drawWhenShown(this.el, () => this.render())); // The flows that the selectors offer.
    racks.watch(this.el);
    this.render();
    this.el.addEventListener('change', (e) => {
      const t = (e.target as HTMLElement).closest<HTMLSelectElement>('select[data-pm-input], select[data-pm-ext]');
      if (!t) return;
      if (t.dataset.pmExt) premix.set({ id: 'M457A', ch: t.dataset.pmExt as Bus, ext: t.value, ...(t.value ? { source: 'ext' } : {}) });
      else premix.set({ id: t.dataset.pmMixer as MixerId, input: +t.dataset.pmInput!, flow: t.value });
    });
    this.el.addEventListener('click', (e) => {
      const tp = (e.target as HTMLElement).closest<HTMLElement>('.pm-tape[data-mtape]');
      if (tp) { e.stopPropagation(); editTape(tp, tapes, () => this.render(), 16); return; }
      const nm = (e.target as HTMLElement).closest<HTMLElement>('[data-pm-bus-name]');
      if (nm) {
        const ch = nm.dataset.pmBusName as 'a' | 'b';
        openDotKeyboard({
          title: `CHANNEL ${ch.toUpperCase()} NAME`, value: BUS_NAMES[ch] ?? '', max: 8, words: Object.values(BUS_NAMES),
          done: (v) => {
            setBusName(ch, v);
            this.el.querySelectorAll<HTMLElement>(`[data-pm-bus-name="${ch}"]`).forEach((x) => setDotName(x, busName(ch), 8, 'yellow'));
            this.el.querySelectorAll<HTMLElement>(`[data-pm-bus="${ch}"]`).forEach((x) => { x.textContent = busName(ch); });
          },
        });
        return;
      }
      const b = (e.target as HTMLElement).closest<HTMLElement>('button[data-ir-mod]');
      if (!b || !premix.online) return;
      const id = b.dataset.irMod!, key = b.dataset.irKey!;
      const ab = /^([ab])(\d)$/.exec(key), src = /^src_([ab])$/.exec(key);
      if (ab) { const n = +ab[2], i = premix.mixer(id).inputs[n - 1]; premix.set({ id: id as MixerId, input: n, [ab[1]]: !i[ab[1] as Bus] }); }
      else if (src) premix.set({ id: 'M457A', ch: src[1] as Bus, source: b.dataset.irVal === '1' ? 'ext' : 'mix' });
      this.render();
    });
    this.el.addEventListener('pointerdown', (e) => this.drag(e));
    this.el.addEventListener('wheel', (e) => this.wheel(e), { passive: false });
    shownFrames(this.el, () => this.paint());
    return this;
  }

  /** Draws the rack again, but not while a tape or a knob is in use. */
  private render(): void {
    if (tapeBusy(this.el)) return;
    if (this.dragging) return;
    // Only the modules that changed are drawn again (src/modules/rack-patch.ts).
    patchRack(this.el, `<div class="wbs-bay ir-bay pm-bay">${MIXERS.map(m457Html).join('')}${m457aHtml()}</div>`);
    this.el.querySelectorAll<HTMLElement>('[data-pm-bus-name]').forEach((e) => setDotName(e, busName(e.dataset.pmBusName as 'a' | 'b'), 8, 'yellow'));
    fitVus(this.el); // The size of the M466M / M467 VU on this module.
    this.stamp = -1;
  }

  /** Turns a knob to place `t` (0 … 1), sends it, and turns the knob at once. */
  private turn(knob: HTMLElement, t: number): void {
    const k = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    const v = fromT(k.k, Math.max(0, Math.min(1, t)));
    if (v === k.now) return;
    k.send(v);
    knob.querySelectorAll('.ir-rot').forEach((g) => g.setAttribute('transform', `rotate(${(-150 + 300 * toT(k.k, v)).toFixed(1)})`));
    knob.title = `${k.k.label} ${k.k.fmt!(v)}`;
  }

  /** Turns a knob by a vertical drag. */
  private drag(e: PointerEvent): void {
    const knob = (e.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !premix.online) return;
    const k = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    e.preventDefault();
    knob.setPointerCapture(e.pointerId);
    this.dragging = true;
    const y0 = e.clientY, start = toT(k.k, k.now);
    const move = (m: PointerEvent) => this.turn(knob, start + (y0 - m.clientY) / 160);
    const up = () => { knob.removeEventListener('pointermove', move); this.dragging = false; this.render(); };
    knob.addEventListener('pointermove', move);
    knob.addEventListener('pointerup', up, { once: true });
    knob.addEventListener('pointercancel', up, { once: true });
  }

  /** Turns a knob by the wheel. */
  private wheel(e: WheelEvent): void {
    const knob = (e.target as HTMLElement).closest<HTMLElement>('.ir-knob[data-ir-mod]');
    if (!knob || !premix.online) return;
    const k = knobOf(knob.dataset.irMod!, knob.dataset.irKey!);
    if (!k) return;
    e.preventDefault();
    this.turn(knob, toT(k.k, k.now) + (e.deltaY < 0 ? 0.02 : -0.02));
  }

  /** Paints the signal lamps after a new answer of the TAP, and the VUs at each frame while they move. Why: the frame loop calls it while the rack shows. */
  private paint(): void {
    const fresh = premix.stamp !== this.stamp;
    this.stamp = premix.stamp;
    if (fresh) {
      for (const id of MIXERS) {
        premix.mixer(id).inputs.forEach((i, k) => {
          const lit = premix.online && Math.max(-120, ...i.dbfs) > -50;
          this.el.querySelector(`[data-pm="${id}"] [data-ir-lamp="sig${k + 1}"]`)?.classList.toggle('lit', lit);
        });
      }
    }
    for (const ch of ['a', 'b'] as const) {
      const needle = this.el.querySelector(`[data-pm="M457A"] [data-ir-vu="vu_${ch}"] .ir-vu-needle`);
      const d = premix.s.master[ch].dbfs;
      // 0 VU is −20 dBFS of the console.
      if (needle) moveVane(needle, premix.online && d.length ? Math.max(...d) + 20 : -30);
    }
  }
}
