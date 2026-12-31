/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The client of the PL800 Multi-track Loop Players. The TAP (the Ward-Beck Audio Tap) plays them (SUB MODULE - Loop-Player.WBSps.ca/rust, /api/loops).
 *
 * It polls five times a second while a PL800 shows. It sends a change, and the answer of the TAP is the new state.
 *
 * Why a separate file: the five PL800 faces share one state. Used by: PL800.ts, src/views/carts-view.ts.
 */

import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The address of the TAP. */
const DAEMON = tapBase();

/** One row as /api/loops gives it: its file, its channels and where they land on the flow (first, count). */
export interface LoopFile { track: string; name: string; 'ch': number; first: number; count: number; 'secs': number; ready: boolean; error: string }
/** One PL800: its 16-channel flow, PLAY and LOOP, the time into its pass and the pass length, and its eight rows. */
export interface LoopPlayer { flow: string; playing: boolean; loop: boolean; 'pos_s': number; 'secs': number; files: LoopFile[] }
/** One file of the loop library. */
export interface LoopTrack { path: string; name: string; 'secs': number; 'ch': number }
/** The whole state of GET /api/loops. */
export interface Loops { running: boolean; 'dir': string; library: LoopTrack[]; modules: LoopPlayer[]; error: string; samples?: { state: string } }

/** The number of PL800s (CARTS rack 2) and of rows on each. */
export const MODULE_COUNT = 5;
export const FILES = 8;

/** Gives the folders of the library that hold files (a stem set: one pick fills the rows), with their file count. */
export const folders = (library: LoopTrack[]): { path: string; count: number }[] => {
  const counts = new Map<string, number>();
  for (const track of library) { const slash = track.path.lastIndexOf('/'); if (slash > 0) counts.set(track.path.slice(0, slash), (counts.get(track.path.slice(0, slash)) ?? 0) + 1); }
  return [...counts].sort((first, second) => first[0].localeCompare(second[0])).map(([path, count]) => ({ path, count: count }));
};
/** Gives an empty row. */
const blankFile = (): LoopFile => ({ track: '', name: '', ch: 0, first: 1, count: 0, secs: 0, ready: false, error: '' });
/** Gives the state with no TAP (nothing lit: the TAP holds the LOOP keys). Why: the rack draws before the first answer and when the TAP stops. */
const blank = (): Loops => ({
  running: false, dir: '', library: [], error: '',
  modules: Array.from({ length: MODULE_COUNT }, (_, moduleIndex) => ({ flow: `wbs-loops-pl800-${moduleIndex + 1}`, playing: false, loop: false, pos_s: 0, secs: 0, files: Array.from({ length: FILES }, blankFile) })),
});

/** The poller and sender of /api/loops. Why: one client keeps one state for the five faces. */
class LoopsClient {
  /** The state. */
  state: Loops = blank();
  online = false;
  /** Increases with each answer (for the lamps). `shape` changes only when more than the playheads changed. */
  stamp = 0;
  private shape = '';
  private listeners = new Set<() => void>();
  private timer = new ShownTimer(200, () => void this.poll());
  private busy = false;

  /** Adds a listener for a change of shape. Why: the view redraws only then. */
  onChange(callback: () => void): void { this.listeners.add(callback); }
  /** Polls only while `element` shows. Why: hidden views must not load the TAP ("lazy off screen"). */
  watch(element: Element): void { this.timer.watch(element); }

  /** Keeps a new state from the TAP and tells the listeners when its shape changed. */
  private take(answer: Partial<Loops>): void {
    this.state = { ...blank(), ...answer } as Loops;
    this.online = true;
    this.stamp++;
    const shape = JSON.stringify([this.state.library, this.state.error, this.state.modules.map((player) => [player.loop, player.files.map((file) => [file.track, file.ready, file.error, file.first, file.count])])]);
    if (shape !== this.shape) { this.shape = shape; this.listeners.forEach((listener) => listener()); }
    // the rack is on screen (the client polls only then): the TAP fetches its sample tracks
    if (this.state.samples?.state === 'idle') void this.send({ samples: true });
  }

  /** Gets /api/loops once. With no answer, the state goes blank and offline. */
  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      this.take(await (await fetch(`${DAEMON}/api/loops`, { cache: 'no-store' })).json());
    } catch {
      if (this.online || !this.shape) { this.online = false; this.state = blank(); this.shape = 'off'; this.stamp++; this.listeners.forEach((listener) => listener()); }
    } finally {
      this.busy = false;
    }
  }

  /** Sends a change; the answer is the new state. Why: each key and pick of the faces goes through here. */
  async send(body: Record<string, unknown>): Promise<void> {
    if (!this.online) return;
    try {
      const response = await fetch(`${DAEMON}/api/loops`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
      if (response.ok) this.take(await response.json());
    } catch { /* The next poll gives the state. */ }
  }
}

/** The one client of the PL800s. */
export const loops = new LoopsClient();
