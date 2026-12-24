/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the PL800 Multi-track Loop Player (XTM.WBSps.ca#134: "crowd beds in 5.1 for a venue, an 8-track
 * walk-in, stems that must start on the same sample"). Two wide.
 *
 *   8 rows        Each a red dot screen with its file; a click opens the loop library to pick another. Under it, in
 *                 silk, the flow channels the file lands on (1-8, 9-16 …). Green while the group plays.
 *   time screen   The time into the pass (red; green while it plays).
 *   PLAY          Every file of the group starts on one TAI (International Atomic Time) sample. Again: stop. Lit while it plays.
 *   LOOP          Latches: the group loops without a seam. Off while it plays: it ends the pass it is in.
 *   top screw     RESCAN the loop library (the TAP's ~/Music/Loops).
 *   audio flux capacitor     The eight-channel swim-lane eye of the flow (the S482's), drawn by src/views/carts-view.ts.
 *   pick          A row's menu lists the folders first: a folder fills the rows from that one in name order (a stem
 *                 set of 8 tracks or more); then the files (a multichannel file lays its channels on the next lanes).
 * PL800 1 and 2 loop the counting voices from the start (the `WBS Count` folder, 1-8 and 9-16: track n says its number).
 *
 * The TAP (the Ward-Beck Audio Tap) writes the group as one 16-channel flow, wbs-loops-pl800-<n>.
 *
 * Why a separate file: each module face has its own file. Used by: src/views/carts-view.ts.
 */

import { loops, FILES } from './loops';
import { setDotName } from '../../src/views/xtm/lib/dot-name';

/** Escapes text for HTML (HyperText Markup Language). */
const escapeHtml = (value: unknown) => String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));
/** The characters of each row's screen. */
export const PL800_SCREEN_COLUMNS = 12;

/** Gives a time in seconds as minutes:seconds (m:ss). */
const clock = (seconds: number): string => {
  const whole = Math.max(0, Math.floor(seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`;
};

/** Draws PL800 `moduleIndex` (0-based); `rackBreak`: it starts a new rack. Why: the CARTS view draws five. */
export function pl800Html(moduleIndex: number, rackBreak = false): string {
  const player = loops.state.modules[moduleIndex]!, on = loops.online;
  const rows = player.files.map((file, rowIndex) => {
    const what = file.track ? `${file.name} · ${file.ch} ch${file.count < file.ch ? ` (${file.count} fit)` : ''}${file.error ? ` · ${file.error}` : ''}` : 'empty: click to pick a file';
    const channels = file.track && file.count ? (file.count === 1 ? `${file.first}` : `${file.first}-${file.first + file.count - 1}`) : '';
    return `<div class="pl8-row"><span class="dm-name pl8-scr" role="button" tabindex="0" aria-haspopup="listbox" data-pl8-pick="${moduleIndex}:${rowIndex}" aria-label="${escapeHtml(`PL800 #${moduleIndex + 1} row ${rowIndex + 1}: ${what}`)}" title="${escapeHtml(what)}"></span><span class="pl8-ch" title="${escapeHtml(channels ? `flow channels ${channels}` : '')}">${channels}</span></div>`;
  }).join('');
  return `<section class="wbs-mod pl800-mod" data-pl8="${moduleIndex}" data-rack-units="2"${rackBreak ? ' data-rack-break="rack"' : ''} aria-label="PL800 multi-track loop player #${moduleIndex + 1}" title="${escapeHtml(`PL800 #${moduleIndex + 1}: up to ${FILES} files started on one sample, on ${player.flow} (16 channels)${on ? '' : ' · start the Ward-Beck Audio Tap: it plays the loops'}`)}">
    <div class="wbs-mod-top"><span>WBS</span><button type="button" class="wbs-screw pl8-screw" data-pl8-rescan="${moduleIndex}" aria-label="RESCAN the loop library" title="${escapeHtml(`RESCAN the loop library (${loops.state.dir || 'the TAP\'s ~/Music/Loops'})`)}"${on ? '' : ' disabled'}></button><span>PL800</span></div>
    <div class="pl8-eye"><canvas data-pl8-eye="${moduleIndex}" role="img" aria-label="${escapeHtml(`PL800 #${moduleIndex + 1}: the eight-channel audio flux capacitor of ${player.flow}`)}"></canvas></div>
    <div class="pl8-rows">${rows}</div>
    <div class="pl8-foot">
      <span class="dm-name pl8-time" data-pl8-time="${moduleIndex}" aria-live="off"></span>
      <div class="pl8-keys">
        <button type="button" class="wbs-key pl8-play" data-pl8-play="${moduleIndex}" aria-pressed="false"${on ? '' : ' disabled'} title="PLAY: every file from its first sample, together; again to stop">PLAY</button>
        <button type="button" class="wbs-key pl8-loop${player.loop ? ' active' : ''}" data-pl8-loop="${moduleIndex}" aria-pressed="${player.loop}"${on ? '' : ' disabled'} title="LOOP: the group starts again without a seam; off while playing: it ends this pass">LOOP</button>
      </div>
    </div>
    <div class="wbs-mod-does">LOOP PLAYER</div>
  </section>`;
}

/** Updates the screens and PLAY of PL800 `moduleIndex` after each answer of the TAP. Why: a full redraw each poll costs too much. */
export function paintPl800(root: ParentNode, moduleIndex: number): void {
  const player = loops.state.modules[moduleIndex]!;
  const ink = player.playing ? 'green' : 'red';
  player.files.forEach((file, rowIndex) => {
    const text = file.track ? (file.ready || file.error ? file.name : 'LOADING') : '';
    setDotName(root.querySelector(`[data-pl8-pick="${moduleIndex}:${rowIndex}"]`), text, PL800_SCREEN_COLUMNS, file.track && file.ready ? ink : 'red');
  });
  setDotName(root.querySelector(`[data-pl8-time="${moduleIndex}"]`), player.secs ? `${clock(player.pos_s)} ${clock(player.secs)}` : '', 10, ink, 1, 'right');
  const play = root.querySelector<HTMLElement>(`[data-pl8-play="${moduleIndex}"]`);
  if (play) { play.classList.toggle('active', player.playing); play.setAttribute('aria-pressed', String(player.playing)); }
}
