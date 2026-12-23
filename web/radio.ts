/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck Systems Ltd). */
/**
 * The client of GET and POST /api/radiomix (PreMix.WBSps.ca/rust/src/radio.rs): the state of the M450 Radio Mixer.
 *
 * Why: one client keeps one state for the face. It polls only while the view shows ("lazy off screen").
 */
import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

const DAEMON = tapBase();

/** What /api/radiomix says. */
export interface RadioState {
  id: string; input: 'a' | 'b'; level_db: number; m1: boolean; m2: boolean; phone: boolean;
  flow_a: string; flow_b: string; label_a: string; label_b: string; error: string;
  dbfs: { input: number[]; m1: number[]; m2: number[]; phone: number[] };
}
/** What POST /api/radiomix takes. */
export type RadioPost = Partial<Pick<RadioState, 'input' | 'level_db' | 'm1' | 'm2' | 'phone' | 'flow_a' | 'flow_b'>>;

const fresh = (): RadioState => ({ id: 'M450', input: 'a', level_db: 0, m1: true, m2: false, phone: false, flow_a: '', flow_b: '', label_a: '', label_b: '', error: '', dbfs: { input: [], m1: [], m2: [], phone: [] } });

class RadioClient {
  state: RadioState = fresh();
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
      this.state = { ...fresh(), ...(await (await fetch(`${DAEMON}/api/radiomix`, { cache: 'no-store' })).json()) };
      this.online = true;
      this.stamp++;
    } catch {
      if (this.online) { this.online = false; this.stamp++; this.shape = ''; this.emit(); } else if (!this.shape) { this.shape = 'off'; this.emit(); }
      return;
    } finally { this.busy = false; }
    const { dbfs: _meters, ...settings } = this.state;
    const shape = JSON.stringify(settings);
    if (shape !== this.shape) { this.shape = shape; this.emit(); }
  }

  /** Sends a change and shows it at once. */
  set(body: RadioPost): void {
    if (!this.online) return;
    Object.assign(this.state, body);
    this.stamp++;
    void fetch(`${DAEMON}/api/radiomix`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) })
      .catch(() => {}).finally(() => { this.shape = ''; void this.poll(); });
  }
}

/** The one client of the M450. */
export const radio = new RadioClient();
