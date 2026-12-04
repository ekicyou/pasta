// ReloadShiori - SHIORI を読み込み直し、pasta.log の印と get_status で終わりを待ち、増えた誤りと警告を集める
//
// vscode に触らない純粋なモジュール。再生は頼まない。時計を持たず、待ちは ctx.sleep の回数で数える。

import { CALL_TIMEOUT_MS, type CallResult, type Endpoint, callTool, describeResult, lastLogId, parseLogEntries } from './mcpClient.ts';
import type { GhostIO } from './ghostIO.ts';
import {
  type GhostTarget, debugDecision, type PastaLogLocation, loadCompletion, openLogCursor, parsePastaLogLine, pastaLogPath, readNewLines, readText,
} from './ghostFiles.ts';

export interface Timing {
  readonly loadTimeoutMs: number;     // 20000
  readonly pollIntervalMs: number;    // 250
  readonly scriptLogWaitMs: number;   // 5000（RunScene）
  readonly dumpWaitMs: number;        // 5000（DumpVariables）
  readonly callTimeoutMs: number;     // CALL_TIMEOUT_MS
}
export const DEFAULT_TIMING: Timing = {
  loadTimeoutMs: 20000, pollIntervalMs: 250, scriptLogWaitMs: 5000, dumpWaitMs: 5000, callTimeoutMs: CALL_TIMEOUT_MS,
};

export interface FlowContext {
  readonly io: GhostIO;
  readonly endpoint: Endpoint;
  readonly ghost: GhostTarget;
  readonly timing: Timing;
  readonly sleep: (ms: number) => Promise<void>;
}

export interface LoadIssue { readonly source: 'pasta.log' | 'baseware'; readonly text: string }

export type ReloadOutcome =
  | { kind: 'refused'; result: CallResult }  // reload（か前の get_log）が NG・届かない・形が違う
  | {
      kind: 'done';
      finished: boolean;              // 印を見たか（false＝時間切れ）
      settled: boolean;               // 印の後、get_status から talking・scriptbusy が消えたか
      lastStatus: string;             // get_status の最後の答え（落ち着かなかったときの添え書き）
      loaded: boolean | undefined;    // 印の loaded の値
      debug: boolean | undefined;     // 印より前の有効・無効の行のうち最後のもの（無ければ分からない）
      errors: readonly LoadIssue[];
      warnings: readonly LoadIssue[];
      pastaLogReadable: boolean;
      pastaLog: PastaLogLocation;     // 場所と、file_path を読めなかったときの添え書き
    };

/** shiori は辞書だけ、ghost は SHIORI とシェルなどゴースト全体 */
export type ReloadTarget = 'shiori' | 'ghost';

export async function reloadAndWait(ctx: FlowContext, target: ReloadTarget = 'shiori'): Promise<ReloadOutcome> {
  const { io, endpoint: { port }, ghost: { root, master }, timing } = ctx;
  const pastaLog = pastaLogPath(io, master, await readText(io, io.join(master, 'pasta.toml')));
  let cursor = await openLogCursor(io, pastaLog.path);
  const sinceId = await lastLogId(io, port, 'error', root, timing.callTimeoutMs);
  if (typeof sinceId !== 'number') {
    return { kind: 'refused', result: sinceId };
  }
  const reload = await callTool(io, port, 'reload', { target, ghost_name: root }, timing.callTimeoutMs);
  if (reload.kind !== 'ok') {
    return { kind: 'refused', result: reload };
  }

  const errors: LoadIssue[] = [];
  const warnings: LoadIssue[] = [];
  let finished = false;
  let loaded: boolean | undefined;
  let debug: boolean | undefined;
  let pastaLogReadable = false;
  let settled = false;
  let lastStatus = '';
  const maxSleeps = Math.ceil(timing.loadTimeoutMs / timing.pollIntervalMs);
  for (let slept = 0; ; slept++) {
    if (!finished) {
      const read = await readNewLines(io, cursor); // 無い間も引き直し、最後の結果で「読めない」を決める
      pastaLogReadable = read !== undefined;
      for (const line of read?.lines ?? []) {
        const mark = loadCompletion(line);
        debug = debugDecision(line) ?? debug;
        const level = parsePastaLogLine(line).level;
        if (level === 'ERROR' || mark?.loaded === false) {
          errors.push({ source: 'pasta.log', text: line });
        } else if (level === 'WARN') {
          warnings.push({ source: 'pasta.log', text: line });
        }
        if (mark) {
          finished = true;
          loaded = mark.loaded;
          break; // 印より後の行は数えない
        }
      }
      if (read) {
        cursor = read.next;
      }
    }
    if (finished) {
      // 印は SHIORI の load の中で出る。SSP の reload は非同期で、後処理の間は送ったイベントを空振りか抱え込みにする
      const status = await callTool(io, port, 'get_status', { ghost_name: root }, timing.callTimeoutMs);
      lastStatus = describeResult(status);
      settled = status.kind === 'ok' && isQuiet(status.text);
      if (settled) {
        break;
      }
    }
    if (slept >= maxSleeps) {
      break;
    }
    await ctx.sleep(timing.pollIntervalMs);
  }

  const after = await callTool(io, port, 'get_log', { log_type: 'error', ghost_name: root, since_id: sinceId }, timing.callTimeoutMs);
  if (after.kind === 'ok') {
    for (const e of parseLogEntries(after.text)) {
      (/warn/i.test(e.label) ? warnings : errors).push({ source: 'baseware', text: `[${e.label}] ${e.text}` });
    }
  } else {
    // 読めなければ誤りが無いとは言えないので、誤りに数えて再生を止める
    errors.push({ source: 'baseware', text: `誤りの記録を読めませんでした: ${describeResult(after)}` });
  }
  return { kind: 'done', finished, settled, lastStatus, loaded, debug, errors, warnings, pastaLogReadable, pastaLog };
}

/** get_status の旗（カンマ区切り）に talking も scriptbusy も無い */
function isQuiet(status: string): boolean {
  return !status.split(',').some((f) => f.trim() === 'talking' || f.trim() === 'scriptbusy');
}

/** 再生してよくない（頼めなかった・時間切れ・落ち着かない・loaded=false・誤りが 1 つ以上） */
export function blocksPlayback(outcome: ReloadOutcome): boolean {
  return outcome.kind === 'refused' || !outcome.finished || !outcome.settled || outcome.loaded === false || outcome.errors.length > 0;
}

const TIMEOUT_TEXT = '読み込みの終わりを確かめられませんでした';
const UNSETTLED_TEXT = 'ゴーストが落ち着くのを確かめられませんでした';

export function formatReload(outcome: ReloadOutcome, target: ReloadTarget = 'shiori'): { lines: string[]; notice?: string } {
  if (outcome.kind === 'refused') {
    const text = `${target === 'ghost' ? 'ゴーストの' : 'SHIORI の'}読み込み直しを頼めませんでした: ${describeResult(outcome.result)}`;
    return { lines: [text], notice: text };
  }
  const { finished, settled, errors, warnings } = outcome;
  const lines: string[] = [];
  if (!finished) {
    lines.push(`${TIMEOUT_TEXT}（pasta.log に読み込みの終わりの行が出ませんでした。pasta.toml の [logging] の level・filter も確かめてください）`);
  } else if (!settled) {
    lines.push(`${UNSETTLED_TEXT}（get_status の talking・scriptbusy が消えませんでした。最後の答え: ${outcome.lastStatus}）`);
  }
  if (finished && errors.length === 0 && warnings.length === 0) {
    lines.push('読み込みは誤り無く終わりました');
  } else {
    lines.push(`誤り ${errors.length} 件・警告 ${warnings.length} 件`);
    const list = (head: string, issues: readonly LoadIssue[]) => {
      if (issues.length > 0) {
        lines.push(head, ...issues.map((i) => `  ${i.source === 'pasta.log' ? '[pasta.log]' : '[ベースウェア]'} ${i.text}`));
      }
    };
    list('誤り:', errors);
    list('警告:', warnings);
  }
  if (!outcome.pastaLogReadable) {
    lines.push(`pasta.log を読めなかったため、ベースウェアの誤りの記録だけで要約しました（${outcome.pastaLog.path}）`);
  }
  if (outcome.pastaLog.note) {
    lines.push(outcome.pastaLog.note);
  }
  const notice = !finished ? TIMEOUT_TEXT
    : !settled ? UNSETTLED_TEXT
    : errors.length > 0 ? `読み込みの誤りが ${errors.length} 件あります`
    : undefined;
  return notice ? { lines, notice } : { lines };
}
