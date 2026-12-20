/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the PL800 Multi-track Loop Player (XTM.WBSps.ca#134: "crowd beds in 5.1 for a venue, an 8-track
 * walk-in, stems that must start on the same sample"). Two wide.
 *
 *   8 rows        Each a red dot screen with its file; a click opens the loop library to pick another. Under it, in
 *                 silk, the flow channels the file lands on (1-8, 9-16 …). Green while the group plays.
 *   time screen   The time into the pass (red; green while it plays).
 *   PLAY          Every file of the group starts on one TAI sample. Again: stop. Lit while it plays.
 *   LOOP          Latches: the group loops without a seam. Off while it plays: it ends the pass it is in.
 *   top screw     RESCAN the loop library (the TAP's ~/Music/Loops).
 *   audio flux capacitor     The eight-channel swim-lane eye of the flow (the S482's), drawn by src/views/carts-view.ts.
 *   pick          A row's menu lists the folders first: a folder fills the rows from that one in name order (a stem
 *                 set of 8 tracks or more); then the files (a multichannel file lays its channels on the next lanes).
 * PL800 1 and 2 loop the counting voices from the start (WBS Count/1-8, 9-16: track n says its number).
 *
 * The TAP writes the group as one 16-channel flow, wbs-loops-pl800-<n>.
 *
 * Why a separate file: each module face has its own file. Used by: src/views/carts-view.ts.
 */

import { loops, FILES } from './loops';
import { setDotName } from '../../src/views/xtm/lib/dot-name';

/** Escapes text for HTML. */
const esc = (v: unknown) => String(v ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]!));
/** The characters of each row's screen. */
export const PL8_COLS = 12;

/** Gives a time in seconds as m:ss. */
const clock = (secs: number): string => {
  const t = Math.max(0, Math.floor(secs));
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, '0')}`;
};

/** Draws PL800 `m` (0-based); `rackBreak`: it starts a new rack. Why: the CARTS view draws five. */
export function pl800Html(m: number, rackBreak = false): string {
  const p = loops.s.modules[m]!, on = loops.online;
  const rows = p.files.map((f, i) => {
    const what = f.track ? `${f.name} · ${f.ch} ch${f.count < f.ch ? ` (${f.count} fit)` : ''}${f.error ? ` · ${f.error}` : ''}` : 'empty: click to pick a file';
    const chs = f.track && f.count ? (f.count === 1 ? `${f.first}` : `${f.first}-${f.first + f.count - 1}`) : '';
    return `<div class="pl8-row"><span class="dm-name pl8-scr" role="button" tabindex="0" aria-haspopup="listbox" data-pl8-pick="${m}:${i}" aria-label="${esc(`PL800 #${m + 1} row ${i + 1}: ${what}`)}" title="${esc(what)}"></span><span class="pl8-ch" title="${esc(chs ? `flow channels ${chs}` : '')}">${chs}</span></div>`;
  }).join('');
  return `<section class="wbs-mod pl800-mod" data-pl8="${m}" data-rack-units="2"${rackBreak ? ' data-rack-break="rack"' : ''} aria-label="PL800 multi-track loop player #${m + 1}" title="${esc(`PL800 #${m + 1}: up to ${FILES} files started on one sample, on ${p.flow} (16 channels)${on ? '' : ' · start the Ward-Beck Audio Tap: it plays the loops'}`)}">
    <div class="wbs-mod-top"><span>WBS</span><button type="button" class="wbs-screw pl8-screw" data-pl8-rescan="${m}" aria-label="RESCAN the loop library" title="${esc(`RESCAN the loop library (${loops.s.dir || 'the TAP\'s ~/Music/Loops'})`)}"${on ? '' : ' disabled'}></button><span>PL800</span></div>
    <div class="pl8-eye"><canvas data-pl8-eye="${m}" role="img" aria-label="${esc(`PL800 #${m + 1}: the eight-channel audio flux capacitor of ${p.flow}`)}"></canvas></div>
    <div class="pl8-rows">${rows}</div>
    <div class="pl8-foot">
      <span class="dm-name pl8-time" data-pl8-time="${m}" aria-live="off"></span>
      <div class="pl8-keys">
        <button type="button" class="wbs-key pl8-play" data-pl8-play="${m}" aria-pressed="false"${on ? '' : ' disabled'} title="PLAY: every file from its first sample, together; again to stop">PLAY</button>
        <button type="button" class="wbs-key pl8-loop${p.loop ? ' active' : ''}" data-pl8-loop="${m}" aria-pressed="${p.loop}"${on ? '' : ' disabled'} title="LOOP: the group starts again without a seam; off while playing: it ends this pass">LOOP</button>
      </div>
    </div>
    <div class="wbs-mod-does">LOOP PLAYER</div>
  </section>`;
}

/** Updates the screens and PLAY of PL800 `m` after each answer of the TAP. Why: a full redraw each poll costs too much. */
export function paintPl800(root: ParentNode, m: number): void {
  const p = loops.s.modules[m]!;
  const ink = p.playing ? 'green' : 'red';
  p.files.forEach((f, i) => {
    const text = f.track ? (f.ready || f.error ? f.name : 'LOADING') : '';
    setDotName(root.querySelector(`[data-pl8-pick="${m}:${i}"]`), text, PL8_COLS, f.track && f.ready ? ink : 'red');
  });
  setDotName(root.querySelector(`[data-pl8-time="${m}"]`), p.secs ? `${clock(p.pos_s)} ${clock(p.secs)}` : '', 10, ink, 1, 'right');
  const play = root.querySelector<HTMLElement>(`[data-pl8-play="${m}"]`);
  if (play) { play.classList.toggle('active', p.playing); play.setAttribute('aria-pressed', String(p.playing)); }
}
