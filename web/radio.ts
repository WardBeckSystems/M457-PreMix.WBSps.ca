/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd). */
/**
 * The client of GET and POST /api/radiomix (SUB MODULE - PreMix.WBSps.ca/rust/src/radio.rs): the state of the M450 Radio Mixer.
 *
 * Why: one client keeps one state for the face. It polls only while the view shows ("lazy off screen").
 */
import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

const DAEMON = tapBase();

/** What /api/radiomix says. */
export interface RadioState {
  id: string; n: number; input: 'a' | 'b'; level_db: number; m1: boolean; m2: boolean; phone: boolean;
  flow_a: string; flow_b: string; label_a: string; label_b: string; error: string;
  dbfs: { input: number[]; m1: number[]; m2: number[]; phone: number[] };
}
/** What POST /api/radiomix takes. */
export type RadioPost = Partial<Pick<RadioState, 'input' | 'level_db' | 'm1' | 'm2' | 'phone' | 'flow_a' | 'flow_b'>>;

/** How many M450 fill the bucket (user, 2026-12-22: "put 10 of them in the rack"). */
export const RADIO_COUNT = 10;

const fresh = (n = 1): RadioState => ({ id: 'M450', n, input: 'a', level_db: 0, m1: true, m2: false, phone: false, flow_a: '', flow_b: '', label_a: '', label_b: '', error: '', dbfs: { input: [], m1: [], m2: [], phone: [] } });

class RadioClient {
  /** The ten radios, the first at 0. */
  states: RadioState[] = Array.from({ length: RADIO_COUNT }, (_, index) => fresh(index + 1));
  online = false;
  stamp = 0;
  private listeners = new Set<() => void>();
  private shape = '';
  private timer = new ShownTimer(100, () => void this.poll());
  private busy = false;
  onChange(listener: () => void): void { this.listeners.add(listener); }
  private emit(): void { this.listeners.forEach((listener) => listener()); }
  watch(element: Element): void { this.timer.watch(element); }

  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const answer = await (await fetch(`${DAEMON}/api/radiomix`, { cache: 'no-store' })).json() as { radios?: Partial<RadioState>[] };
      this.states = Array.from({ length: RADIO_COUNT }, (_, index) => ({ ...fresh(index + 1), ...(answer.radios?.[index] ?? {}) }));
      this.online = true;
      this.stamp++;
    } catch {
      if (this.online) { this.online = false; this.stamp++; this.shape = ''; this.emit(); } else if (!this.shape) { this.shape = 'off'; this.emit(); }
      return;
    } finally { this.busy = false; }
    const shape = JSON.stringify(this.states.map(({ dbfs: _meters, ...settings }) => settings));
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** Gives radio `n` (1 ... 10). */
  state(n: number): RadioState { return this.states[n - 1] ?? this.states[0]!; }

  /** Sends a change to radio `n` and shows it at once. */
  set(n: number, body: RadioPost): void {
    if (!this.online) return;
    Object.assign(this.state(n), body);
    this.stamp++;
    void fetch(`${DAEMON}/api/radiomix`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ n, ...body }) })
      .catch(() => {}).finally(() => { this.shape = ''; void this.poll(); });
  }
}

/** The one client of the M450. */
export const radio = new RadioClient();
