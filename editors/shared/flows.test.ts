// 共有の流れ（読み込み直し・再生・書き出しの待ち・書き換えの頼み）を偽の入出力で確かめる。
// 本物の時計は使わない: sleep は回数を数え、決めた回でファイルを足すだけ。

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createFakeGhostIO, type FakeGhostIO, type PostStep } from './fakeGhostIO.ts';
import type { PostOutcome } from './ghostIO.ts';
import { DEBUG_DISABLED_LINE, DEBUG_ENABLED_LINE, DEBUG_HINT, type GhostTarget } from './ghostFiles.ts';
import { type FlowContext, type ReloadOutcome, type Timing, blocksPlayback, formatReload, reloadAndWait } from './reloadShiori.ts';
import { NO_SCRIPT_GUIDE, formatScene, runScene } from './runSceneAtCursor.ts';
import { dumpVariables, formatDump, formatSet, setSaveVariable } from './dumpVariables.ts';

const ghost: GhostTarget = { root: 'C:\\g', master: 'C:\\g\\ghost\\master', displayName: 'g', key: 'c:\\g' };
const LOG = 'C:\\g\\ghost\\master\\profile\\pasta\\logs\\pasta.log';
const VARS = 'C:\\g\\ghost\\master\\profile\\pasta\\debug\\variables.toml';
// 待ちの上限は sleep 3 回（読み込み・書き出し）・2 回（スクリプトの記録の引き直し）
const timing: Timing = { loadTimeoutMs: 3, pollIntervalMs: 1, scriptLogWaitMs: 2, dumpWaitMs: 3, callTimeoutMs: 100 };

const L = {
  done: (loaded: boolean) => `2026-11-13T00:00:00Z  INFO pasta::windows: SHIORI load entry completed entry="loadu" loaded=${loaded}`,
  error: (t: string) => `2026-11-13T00:00:00Z ERROR pasta_lua::loader: ${t}`,
  debug: (on: boolean) => `2026-11-13T00:00:00Z  INFO pasta::debug_state: ${on ? DEBUG_ENABLED_LINE : DEBUG_DISABLED_LINE}`,
  warn: (t: string) => `2026-11-13T00:00:00Z  WARN pasta_lua::loader: ${t}`,
};
const lines = (...ls: string[]) => ls.map((l) => l + '\n').join('');

/** tools/call の答え（content[0].text） */
const ok = (text: string, isError = false): PostOutcome => ({
  kind: 'response', status: 200, body: JSON.stringify({ jsonrpc: '2.0', id: 1, result: { content: [{ type: 'text', text }], isError } }),
});
/** 答えの前にファイルを触る */
const okAfter = (text: string, act: () => void): PostStep => () => {
  act();
  return ok(text);
};
const NO_LOG = '(no log entries)';
const NO_SCRIPT = 'OK:the ghost returned no script.';
const entry = (id: number, label: string, text: string) => `#${id} 2026/11/13 00:00:00 [${label}] g : ${text}`;

function setup(onSleep: Record<number, (io: FakeGhostIO) => void> = {}) {
  const io = createFakeGhostIO();
  const waits: number[] = [];
  const ctx: FlowContext = {
    io, endpoint: { port: 9801, basewareName: 'SSP' }, ghost, timing,
    sleep: async (ms) => {
      waits.push(ms);
      onSleep[waits.length]?.(io);
    },
  };
  /** n 番目の頼みの tools/call の名前と引数 */
  const call = (n: number) => {
    const p = JSON.parse(io.posts[n].body).params;
    return { name: p.name as string, args: p.arguments };
  };
  return { io, ctx, waits, call };
}

function done(o: ReloadOutcome) {
  assert.equal(o.kind, 'done');
  return o as Extract<ReloadOutcome, { kind: 'done' }>;
}

/** 読み込み直しが誤り無く終わる筋書き（get_log・reload・get_log の 3 回） */
function queueCleanReload(io: FakeGhostIO) {
  io.queuePost(ok(NO_LOG), okAfter('OK', () => io.appendFile(LOG, lines(L.done(true)))), ok(''), ok(NO_LOG));
}

// ---- 読み込み直し ----

test('読み込み直し: 印の行で終わり、前からある行と印より後の行は数えない', async () => {
  const { io, ctx, waits, call } = setup();
  io.setFile(LOG, lines(L.error('前の回'), L.done(false)));
  io.queuePost(
    ok(entry(4, 'error', '前')),
    okAfter('OK', () => io.appendFile(LOG, lines(L.warn('w1'), L.done(true), L.error('後の行')))), ok(''),
    ok(NO_LOG),
  );
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.finished, true);
  assert.equal(o.loaded, true);
  assert.deepEqual(o.errors, []);
  assert.deepEqual(o.warnings, [{ source: 'pasta.log', text: L.warn('w1') }]);
  assert.equal(o.pastaLogReadable, true);
  assert.deepEqual(waits, []);
  assert.equal(blocksPlayback(o), false);
  assert.deepEqual(call(1), { name: 'reload', args: { target: 'shiori', ghost_name: 'C:\\g' } });
  assert.deepEqual(call(2), { name: 'get_status', args: { ghost_name: 'C:\\g' } });
  assert.equal(call(3).args.since_id, 4, '前の番号より後の誤りだけを引く');
});

test('読み込み直し: 有効・無効の欄は印より前の最後の行で決まり、印より後の行では変わらない', async () => {
  const { io, ctx } = setup();
  io.setFile(LOG, lines(L.debug(false)));
  io.queuePost(
    ok(NO_LOG),
    okAfter('OK', () => io.appendFile(LOG, lines(L.debug(false), L.debug(true), L.done(true), L.debug(false)))), ok(''),
    ok(NO_LOG),
  );
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.debug, true);
  assert.ok(!formatReload(o).lines.some((l) => l.includes('Debug')), '結果の文は変えない');
});

test('読み込み直し: 有効・無効の行が無ければ欄は分からない', async () => {
  const { io, ctx } = setup();
  queueCleanReload(io);
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.debug, undefined);
});

test('読み込み直し: loaded=false の印は誤りに数えて止める', async () => {
  const { io, ctx } = setup({ 1: (io) => io.appendFile(LOG, lines(L.done(false))) });
  io.queuePost(ok(NO_LOG), ok('OK'), ok(''), ok(NO_LOG));
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.finished, true);
  assert.equal(o.loaded, false);
  assert.deepEqual(o.errors.map((e) => e.text), [L.done(false)]);
  assert.equal(blocksPlayback(o), true);
  assert.equal(formatReload(o).notice, '読み込みの誤りが 1 件あります');
});

test('読み込み直し: 印が出なければ sleep の上限で時間切れ', async () => {
  const { io, ctx, waits } = setup();
  io.setFile(LOG, '');
  io.queuePost(ok(NO_LOG), ok('OK'), ok(NO_LOG));
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.finished, false);
  assert.deepEqual(waits, [1, 1, 1]);
  assert.equal(blocksPlayback(o), true);
  assert.equal(formatReload(o).notice, '読み込みの終わりを確かめられませんでした');
});

test('読み込み直し: 印の後、get_status から talking・scriptbusy が消えるまで待つ（balloon は残ってよい）', async () => {
  const { io, ctx, waits, call } = setup();
  io.queuePost(
    ok(NO_LOG),
    okAfter('OK', () => io.appendFile(LOG, lines(L.done(true)))),
    ok('talking,scriptbusy'),
    ok('NG:busy', true),
    ok('scriptbusy,balloon(0=0,1=0)'),
    ok('balloon(0=0)'),
    ok(NO_LOG),
  );
  const o = done(await reloadAndWait(ctx, 'ghost'));
  assert.equal(o.settled, true);
  assert.deepEqual(waits, [1, 1, 1]);
  assert.deepEqual([2, 3, 4, 5].map((n) => call(n).name), ['get_status', 'get_status', 'get_status', 'get_status']);
  assert.equal(blocksPlayback(o), false);
});

test('読み込み直し: 上限まで落ち着かなければ再生を止め、最後の答えを添える', async () => {
  const { io, ctx } = setup();
  io.queuePost(
    ok(NO_LOG),
    okAfter('OK', () => io.appendFile(LOG, lines(L.done(true)))),
    ...Array.from({ length: 4 }, () => ok('talking,scriptbusy')),
    ok(NO_LOG),
  );
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.finished, true);
  assert.equal(o.settled, false);
  assert.equal(blocksPlayback(o), true);
  const f = formatReload(o);
  assert.equal(f.notice, 'ゴーストが落ち着くのを確かめられませんでした');
  assert.ok(f.lines.some((l) => l.includes('最後の答え: talking,scriptbusy')));
});

test('読み込み直し: ベースウェアの誤りの記録を誤りと警告に分けて足す・読めなければ誤りに数える', async () => {
  const { io, ctx } = setup();
  io.queuePost(
    ok(NO_LOG),
    okAfter('OK', () => io.appendFile(LOG, lines(L.done(true)))), ok(''),
    ok([entry(1, 'SHIORI error', 'boom'), entry(2, 'warning', 'careful')].join('\n')),
  );
  const o = done(await reloadAndWait(ctx));
  assert.deepEqual(o.errors, [{ source: 'baseware', text: '[SHIORI error] boom' }]);
  assert.deepEqual(o.warnings, [{ source: 'baseware', text: '[warning] careful' }]);
  assert.ok(formatReload(o).lines.includes('  [ベースウェア] [SHIORI error] boom'));

  const b = setup();
  b.io.queuePost(ok(NO_LOG), okAfter('OK', () => b.io.appendFile(LOG, lines(L.done(true)))), ok(''), { kind: 'unreachable', detail: 'ECONNREFUSED' });
  const o2 = done(await reloadAndWait(b.ctx));
  assert.deepEqual(o2.errors, [{ source: 'baseware', text: '誤りの記録を読めませんでした: ECONNREFUSED' }]);
});

test('読み込み直し: pasta.log が読めなければ、ベースウェアの記録だけで要約したと言う', async () => {
  const { io, ctx } = setup();
  io.queuePost(ok(NO_LOG), ok('OK'), ok(entry(1, 'error', 'boom')));
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.pastaLogReadable, false);
  assert.equal(o.finished, false);
  assert.ok(formatReload(o).lines.includes(`pasta.log を読めなかったため、ベースウェアの誤りの記録だけで要約しました（${LOG}）`));
});

test('読み込み直し: BOM 付きの pasta.toml の 1 行目の [logging] を読む', async () => {
  const { io, ctx } = setup();
  const custom = 'C:\\g\\ghost\\master\\profile\\mine\\my.log';
  io.setFile('C:\\g\\ghost\\master\\pasta.toml', '\uFEFF[logging]\nfile_path = "profile/mine/my.log"\n');
  io.queuePost(ok(NO_LOG), okAfter('OK', () => io.appendFile(custom, lines(L.done(true)))), ok(''), ok(NO_LOG));
  const o = done(await reloadAndWait(ctx));
  assert.equal(o.pastaLog.path, custom);
  assert.equal(o.pastaLog.note, undefined);
  assert.equal(o.finished, true);
});

// ---- 再生 ----

test('再生: スクリプトを返す・Reference2 が無ければ references は 2 つ', async () => {
  const { io, ctx, call } = setup();
  queueCleanReload(io);
  io.queuePost(ok(entry(7, 'Ghost:OnTalk', 'x')), ok('OK:\nScript: \\0hello\\e'));
  const o = await runScene(ctx, 'C:\\g\\ghost\\master\\dic\\a.pasta', 12);
  assert.equal(o.kind, 'played');
  assert.equal(o.kind === 'played' && o.script, '\\0hello\\e');
  assert.equal(o.kind === 'played' && o.viaLog, false);
  assert.equal(call(2).name, 'get_status', '落ち着くのを確かめてから送る');
  assert.deepEqual(call(4).args, { log_type: 'script', ghost_name: 'C:\\g', max_count: 1 });
  assert.deepEqual(call(5), {
    name: 'raise_event',
    args: { event: 'OnPastaSceneAt', references: ['C:\\g\\ghost\\master\\dic\\a.pasta', '12'], ghost_name: 'C:\\g' },
  });
  assert.ok(formatScene(o).lines.includes('スクリプト:'));
});

test('再生: ローカル変数を付けると references は 3 つ', async () => {
  const { io, ctx, call } = setup();
  queueCleanReload(io);
  io.queuePost(ok(NO_LOG), ok('Script: \\0x\\e'));
  await runScene(ctx, 'C:\\a.pasta', 3, '{ n = 1 }');
  assert.deepEqual(call(5).args.references, ['C:\\a.pasta', '3', '{ n = 1 }']);
});

test('再生: 204 は案内と、この再生で増えた OnPastaSceneAt: の警告', async () => {
  const { io, ctx } = setup();
  queueCleanReload(io);
  const reason = L.warn('OnPastaSceneAt: シーンが見つかりません');
  io.queuePost(ok(NO_LOG), okAfter(NO_SCRIPT, () => io.appendFile(LOG, lines(reason, L.warn('ほかの警告')))));
  const o = await runScene(ctx, 'C:\\a.pasta', 3);
  assert.equal(o.kind, 'noScript');
  assert.deepEqual(o.kind === 'noScript' && o.reasons, [reason]);
  const f = formatScene(o);
  assert.equal(f.notice, DEBUG_HINT);
  assert.ok(f.lines.some((l) => l.includes('スクリプトを返しませんでした（204）')));
  assert.ok(f.lines.includes(`  ${reason}`));
});

test('再生: 応答が無ければ、送る前の番号より後のスクリプトの記録を引き直して見つける', async () => {
  const { io, ctx, call, waits } = setup();
  queueCleanReload(io);
  io.queuePost(
    ok(entry(7, 'Ghost:OnTalk', 'x')),
    { kind: 'noResponse', detail: 'timeout' },
    ok(NO_LOG),
    ok([entry(8, 'Ghost:OnPastaSceneAt', '\\0old'), entry(9, 'Ghost:OnPastaSceneAt', '\\0new'), entry(10, 'Ghost:OnTalk', 'y')].join('\n')),
  );
  const o = await runScene(ctx, 'C:\\a.pasta', 3);
  assert.equal(o.kind, 'played');
  assert.equal(o.kind === 'played' && o.script, '\\0new');
  assert.equal(o.kind === 'played' && o.viaLog, true);
  assert.equal(call(6).args.since_id, 7);
  assert.equal(io.posts.length, 8,'raise_event は送り直さない');
  assert.deepEqual(waits, [1]);
  assert.ok(formatScene(o).lines.includes('スクリプト（応答が無かったため、再生の記録から）:'));
});

test('再生: 応答が無く、記録にも見つからなければ確かめられなかったと言う', async () => {
  const { io, ctx, waits } = setup();
  queueCleanReload(io);
  io.queuePost(ok(NO_LOG), { kind: 'noResponse', detail: 'timeout' }, ok(NO_LOG), { kind: 'unreachable', detail: 'gone' }, ok(NO_LOG));
  const o = await runScene(ctx, 'C:\\a.pasta', 3);
  assert.equal(o.kind, 'unconfirmed');
  assert.equal(o.kind === 'unconfirmed' && o.detail, 'gone');
  assert.deepEqual(waits, [1, 1]);
  assert.equal(formatScene(o).notice, 'スクリプトを確かめられませんでした');
});

// ---- 書き出しの待ち ----

test('書き出しの待ち: 更新時刻が進むまで待ってから読む', async () => {
  const { io, ctx, waits, call } = setup({ 2: (io) => io.setFile(VARS, 'new = 1\n') });
  io.setFile(VARS, 'old = 1\n');
  io.queuePost(ok(NO_SCRIPT));
  const o = await dumpVariables(ctx);
  assert.equal(o.kind, 'shown');
  assert.equal(o.kind === 'shown' && o.text, 'new = 1\n');
  assert.deepEqual(waits, [1, 1]);
  assert.deepEqual(call(0).args, { event: 'OnPastaDumpVariables', references: [], ghost_name: 'C:\\g' });
});

test('書き出しの待ち: 更新時刻が進まなければ古いとして、OnPastaDumpVariables: の行を添える', async () => {
  const { io, ctx, waits } = setup();
  io.setFile(VARS, 'old = 1\n');
  const reason = L.warn('OnPastaDumpVariables: デバッグが無効です');
  io.queuePost(okAfter(NO_SCRIPT, () => io.appendFile(LOG, lines(reason))));
  const o = await dumpVariables(ctx);
  assert.equal(o.kind, 'stale');
  assert.deepEqual(o.kind === 'stale' && o.reasons, [reason]);
  assert.deepEqual(waits, [1, 1, 1]);
  const f = formatDump(o);
  assert.ok(!f.lines.some((l) => l.includes('old = 1')), '古い中身は出さない');
  assert.ok(f.lines.includes(`  ${reason}`));
  assert.equal(f.notice, DEBUG_HINT);
});

test('書き出しの待ち: 書き出されたのに読めなければ、デバッグの案内でなく読めなかったと場所を出す（6.5）', async () => {
  const { io, ctx } = setup({ 1: (io) => io.setFile(VARS, 'new = 1\n') });
  io.setFile(VARS, 'old = 1\n');
  const read = io.read.bind(io);
  // 書き出しの後は開けない（ロックなど）
  let locked = false;
  Object.assign(io, { read: (p: string, s: number) => (locked && p === VARS ? Promise.resolve(undefined) : read(p, s)) });
  io.queuePost(okAfter(NO_SCRIPT, () => { locked = true; }));
  const o = await dumpVariables(ctx);
  assert.equal(o.kind, 'unreadable');
  const f = formatDump(o);
  assert.ok(f.lines[0].includes(VARS) && f.lines[0].includes('読めませんでした'), f.lines[0]);
  assert.notEqual(f.notice, DEBUG_HINT);
});

// ---- 書き換えの頼み ----

test('書き換えの頼み: references は名前・値・型、204 は成功', async () => {
  const { io, ctx, call } = setup();
  io.queuePost(ok(NO_SCRIPT));
  const change = { type: 'number', value: '3' } as const;
  const o = await setSaveVariable(ctx, '回数', change);
  assert.deepEqual(o, { kind: 'set' });
  assert.deepEqual(call(0).args, { event: 'OnPastaSetSaveVariable', references: ['回数', '3', 'number'], ghost_name: 'C:\\g' });
  assert.deepEqual(formatSet('回数', change, o), { lines: ['＄＊回数 を 3（number）にしました'] });
});

test('書き換えの頼み: 削除は空の値と delete', async () => {
  const { io, ctx, call } = setup();
  io.queuePost(ok(NO_SCRIPT));
  const o = await setSaveVariable(ctx, '回数', { type: 'delete' });
  assert.deepEqual(o, { kind: 'set' });
  assert.deepEqual(call(0).args.references, ['回数', '', 'delete']);
});

test('書き換えの頼み: 表記が返ればゴーストの断り', async () => {
  const { io, ctx } = setup();
  io.queuePost(ok('Script: 【数にできない値：abc】'));
  const change = { type: 'number', value: 'abc' } as const;
  const o = await setSaveVariable(ctx, '回数', change);
  assert.deepEqual(o, { kind: 'refusedByGhost', script: '【数にできない値：abc】' });
  assert.equal(formatSet('回数', change, o).notice, '保存変数を書き換えられませんでした');
});

test('案内の 2 つの文は pasta.toml を含まず、「SHIORI デバッグを有効にする」へ向ける', () => {
  for (const text of [DEBUG_HINT, NO_SCRIPT_GUIDE]) {
    assert.ok(!text.includes('pasta.toml'), text);
    assert.ok(text.includes('「SHIORI デバッグを有効にする」'), text);
  }
});
