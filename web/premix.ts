/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The client of the PRE-MIX rack. The TAP does the mixing (SUB MODULE - PreMix.WBSps.ca/rust, /api/premix).
 *
 * - Two M457 4×2 pre-mixers. Each puts four inputs (SENSITIVITY, MIXER LEVEL, A / B) onto its two summing buses.
 * - The M457A master adds the buses. Each channel has MIX or EXTERNAL, and MASTER LEVEL.
 * - Each bus is any number of channels (the widest input on it).
 *
 * The client polls ten times a second while the rack shows. A change shows at once and goes to the TAP. The next poll
 * gives the state of the TAP.
 *
 * Why a separate file: the M457 face, the M457A face and the view share one state. Used by: index.ts, M457.ts,
 * M457A.ts.
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The address of the TAP. */
const DAEMON = tapBase();

/**
 * The types of GET and POST /api/premix come from the Rust structs of the TAP (rust/src/types.rs and body.rs →
 * tools/gen-types.mjs of the XTM (Ward-Beck XTM console) → api-types.ts). A key renamed on the wire then fails the
 * type check here (#22). The keys stay as the TAP sends them.
 */
export type { PremixInput, Mixer, MasterChannel, Master, Source, PremixPost, InputSet, MasterSet, MixerId, Bus } from './api-types';
import type { PremixInput, Mixer, MasterChannel, Premix as PremixReply, PremixPost } from './api-types';
/** The state the faces draw from: the pre-mixers and the master of the reply. Why: the ranges are fixed in the faces. */
export type PremixState = Pick<PremixReply, 'mixers' | 'master'>;

/** The ids of the two pre-mixers. */
export const MIXERS = ['M457', 'M457.2'];
/** The outputs of the rack. Why: an input must not take them (a loop). */
export const OWN = ['wbs-premix-m457-a', 'wbs-premix-m457-b', 'wbs-premix-m457-2-a', 'wbs-premix-m457-2-b', 'wbs-premix-master-a', 'wbs-premix-master-b'];

/** Gives an input, a pre-mixer and a master channel before the TAP answers. Why: the faces draw before the first answer. */
const freshInput = (): PremixInput => ({ flow: '', label: '', sens_db: 0, level_db: 0, a: true, b: false, dbfs: [] });
const freshMixer = (id: string): Mixer => ({ id, inputs: [0, 1, 2, 3].map(freshInput), out_a: '', out_b: '', a_dbfs: [], b_dbfs: [], channels: 0, error: '' });
const freshChannel = (): MasterChannel => ({ source: 'mix', ext: '', ext_label: '', level_db: 0, dbfs: [], out_flow: '', out_label: '' });

/** The poller and sender of /api/premix. Why: one client keeps one state for all the faces. */
class PremixClient {
  state: PremixState = { mixers: {}, master: { a: freshChannel(), b: freshChannel() } };
  online = false;
  /** Counts the answers of the TAP. The view paints the lamps again only when this changed. */
  stamp = 0;
  private listeners = new Set<() => void>();
  private shape = '';
  private timer = new ShownTimer(100, () => void this.poll());
  private busy = false;

  /** Adds a listener for a change of shape. */
  onChange(listener: () => void): void { this.listeners.add(listener); }
  /** Calls each listener. */
  private emit(): void { this.listeners.forEach((listener) => listener()); }
  /** Polls only while `element` shows. Why: hidden views must not load the TAP ("lazy off screen"). */
  watch(element: Element): void { this.timer.watch(element); }

  /** Gives the pre-mixer with `id`, or a fresh one. */
  mixer(id: string): Mixer { return this.state.mixers[id] ?? freshMixer(id); }

  /** Gets /api/premix once. With no answer, the state goes offline. */
  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const reply: Partial<PremixReply> = await (await fetch(`${DAEMON}/api/premix`, { cache: 'no-store' })).json();
      this.state = { mixers: reply.mixers ?? {}, master: reply.master ?? { a: freshChannel(), b: freshChannel() } };
      this.online = true;
      this.stamp++;
    } catch {
      if (this.online) { this.online = false; this.stamp++; this.shape = ''; this.emit(); }
      else if (!this.shape) { this.shape = 'off'; this.emit(); }
      return;
    } finally {
      this.busy = false;
    }
    // Draw again when more than the meters changed.
    const shape = JSON.stringify([
      Object.values(this.state.mixers).map((mixer) => [mixer.inputs.map((input) => [input.flow, input.label, input.sens_db, input.level_db, input.a, input.b]), mixer.error]),
      (['a', 'b'] as const).map((letter) => { const channel = this.state.master[letter]; return [channel.source, channel.ext, channel.ext_label, channel.level_db]; }),
    ]);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** Sends a change (an input of an M457, or a channel of the M457A) and shows it at once. Why: each knob, key and pick of the faces goes through here. */
  set(body: PremixPost): void {
    if (!this.online) return;
    if (body.id === 'M457A') {
      const { id: _id, ch: channel, ...keys } = body;
      Object.assign(this.state.master[channel], keys);
    } else {
      const { id, input, ...keys } = body;
      Object.assign((this.state.mixers[id] ??= freshMixer(id)).inputs[input - 1], keys);
    }
    this.stamp++;
    void fetch(`${DAEMON}/api/premix`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .catch(() => {})
      .finally(() => { this.shape = ''; void this.poll(); });
  }
}

/** The one client of the PRE-MIX rack. Why: all faces share it. */
export const premix = new PremixClient();

/**
 * The names of the buses A and B, on yellow, as the user writes them. This browser keeps them.
 * Why: user, 2026-12-06: "channel A and B should be Yellow namable and when named then channels inherit the bus name".
 */
const BUS_KEY = 'xtm.premix.bus';
/** The names of the buses, read from this browser at the start. */
export const BUS_NAMES: Record<string, string> = (() => { try { return JSON.parse(localStorage.getItem(BUS_KEY) || '{}'); } catch { return {}; } })();
/** Gives the name of a bus in upper case, or "A" / "B". Why: the M457 keys show the bus names. */
export const busName = (bus: 'a' | 'b') => (BUS_NAMES[bus] || bus).toUpperCase();
/** Keeps the name of a bus in this browser. An empty name clears it. */
export const setBusName = (bus: 'a' | 'b', name: string) => {
  if (name) BUS_NAMES[bus] = name; else delete BUS_NAMES[bus];
  try { localStorage.setItem(BUS_KEY, JSON.stringify(BUS_NAMES)); } catch {}
};
