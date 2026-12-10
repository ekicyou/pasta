// novel-check-test.mjs — novel-check の自己テスト（一時のリポジトリに章と辞書を作って照らす）。

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import {
  NOVEL_GUIDE_REL,
  NOVEL_DIC_REL,
  SKIP_MARKER,
  runNovelCheck,
  reportNovelCheck,
} from './novel-check.mjs';

let passed = 0;
let failed = 0;
const log = (...a) => console.log(...a);
function check(name, cond, detail) {
  if (cond) {
    passed++;
    log(`  PASS  ${name}`);
  } else {
    failed++;
    log(`  FAIL  ${name}${detail ? '  -- ' + detail : ''}`);
  }
}

function writeFile(root, rel, content) {
  const abs = path.join(root, rel);
  fs.mkdirSync(path.dirname(abs), { recursive: true });
  fs.writeFileSync(abs, content, 'utf8');
}

const STORY = [
  '＊物語',
  '＆再生モード：演劇',
  '',
  '  女の子：はじまり。',
  '  男の子：つづき。',
  '  女の子：おわり。',
  '',
].join('\r\n');
const SYSTEM = ['＊メニュー', '  メニュー：えらんで。', ''].join('\r\n');

const fenced = (body, open = '```pasta') => `${open}\n${body}\n\`\`\`\n`;

function makeRepo({ chapters = {}, dics = { '10-story.pasta': STORY, '20-system.pasta': SYSTEM } } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'novel-check-'));
  for (const [name, content] of Object.entries(dics)) writeFile(root, `${NOVEL_DIC_REL}/${name}`, content);
  for (const [name, content] of Object.entries(chapters)) writeFile(root, `${NOVEL_GUIDE_REL}/${name}`, content);
  return root;
}

function withRepo(opts, fn) {
  const root = makeRepo(opts);
  try {
    return fn(root);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
}

const run = (opts) => withRepo(opts, (root) => runNovelCheck(root));
const reasons = (r) => r.problems.map((p) => p.reason).sort().join(',');
const story = (...idx) => idx.map((i) => STORY.split('\r\n')[i]).join('\n');

log('\n== 全体と抜き出し ==');
{
  const r = run({ chapters: { 'a.md': '# 章\n\n' + fenced(STORY.replace(/\r\n/g, '\n')) } });
  check('辞書の全体は通る（CRLF の辞書と LF の章）', r.ok && r.blocks === 1 && r.problems.length === 0,
    JSON.stringify(r));
  const r2 = run({
    chapters: {
      'a.md': '# 章\n\n' + fenced(story(3, 4)) + '\n' + fenced('＊メニュー'),
      'b.md': '# 章\n\n本文だけ。\n',
    },
  });
  check('どの辞書の連続した抜き出しも通る（名前の対を持たない）',
    r2.ok && r2.chapters === 2 && r2.blocks === 2, JSON.stringify(r2));
}

log('\n== ずれと飛び飛びの行 ==');
{
  const r = run({ chapters: { 'a.md': '# 章\n\n' + fenced(story(0)) + '\n' + fenced(story(3, 4) + '\n  女の子：ちがう。') } });
  const p = r.problems[0];
  check('ずれは not-in-dic で落ちる', !r.ok && reasons(r) === 'not-in-dic', JSON.stringify(r));
  check('ずれは章・ブロックの番号・先頭行を持つ',
    p && p.chapter === `${NOVEL_GUIDE_REL}/a.md` && p.block === 2 && p.head === '  女の子：はじまり。',
    JSON.stringify(p));
  check('ずれは近い辞書と最初に違う行を持つ', p && p.nearest === '10-story.pasta' && p.firstDiff === 3,
    JSON.stringify(p));
  const text = reportNovelCheck(r);
  check('表示に章・ブロック・先頭行・理由・近い辞書・違う行が出る',
    text.includes(`PROBLEM  ${NOVEL_GUIDE_REL}/a.md  ブロック 2「  女の子：はじまり。」 [not-in-dic]  近い辞書: 10-story.pasta（ブロックの 3 行目から違う）`),
    text);

  const r2 = run({ chapters: { 'a.md': fenced(story(3, 5)) } });
  check('飛び飛びの行は not-in-dic', !r2.ok && reasons(r2) === 'not-in-dic', JSON.stringify(r2));
  check('飛び飛びの行は 2 行目から違う', r2.problems[0]?.firstDiff === 2, JSON.stringify(r2.problems));

  const r3 = run({ chapters: { 'a.md': fenced('＊どこにも無い') } });
  check('先頭行を含む辞書が無ければ近い辞書は無い',
    r3.problems[0]?.nearest === null && r3.problems[0]?.firstDiff === null, JSON.stringify(r3.problems));
  check('近い辞書が無い時の表示', reportNovelCheck(r3).includes('近い辞書: なし'), reportNovelCheck(r3));
}

log('\n== 説明用の印 ==');
{
  const r = run({ chapters: { 'a.md': `# 章\n\n${SKIP_MARKER}\n` + fenced('＊説明だけの例') + '\n' + fenced(story(0)) } });
  check('印の直後のブロックは照らさずに数える', r.ok && r.skipped === 1 && r.blocks === 1, JSON.stringify(r));
  const r1 = run({ chapters: { 'a.md': fenced(story(0)) + `\n${SKIP_MARKER}\n` + fenced('＊説明だけの例') + '\n' + fenced('＊ずれ') } });
  check('印は直後の 1 ブロックだけを外す',
    !r1.ok && r1.skipped === 1 && r1.problems.length === 1 && r1.problems[0].block === 3, JSON.stringify(r1));

  const r2 = run({ chapters: { 'a.md': `# 章\n\n${SKIP_MARKER}\n\n` + fenced(story(0)) } });
  check('印の直後が開きでなければ orphan-skip-marker', !r2.ok && reasons(r2) === 'orphan-skip-marker',
    JSON.stringify(r2));
  const r3 = run({ chapters: { 'a.md': `# 章\n\n本文。\n${SKIP_MARKER}\n` } });
  check('章の最後の印も orphan-skip-marker', !r3.ok && reasons(r3) === 'orphan-skip-marker', JSON.stringify(r3));
}

log('\n== 字下げ・引用・飾りのフェンス ==');
{
  const cases = [
    ['字下げのフェンス', '- 例:\n  ```pasta\n  ＊物語\n  ```\n', 'indented-fence'],
    ['引用の中のフェンス', '> ```pasta\n> ＊物語\n> ```\n', 'indented-fence'],
    ['飾りのフェンス（title=）', fenced('＊物語', '```pasta title=物語'), 'attributed-fence'],
    ['飾りのフェンス（,ignore）', fenced('＊物語', '```pasta,ignore'), 'attributed-fence'],
  ];
  for (const [name, md, reason] of cases) {
    const r = run({ chapters: { 'a.md': '# 章\n\n' + md } });
    check(`${name}は ${reason}`, !r.ok && reasons(r) === reason, JSON.stringify(r));
  }
}

log('\n== 致命的な失敗 ==');
{
  const r = run({});
  check('章のフォルダが無ければ fatal', !r.ok && r.fatal !== null && r.fatal.includes(NOVEL_GUIDE_REL),
    JSON.stringify(r));
  check('fatal の表示', /FATAL/.test(reportNovelCheck(r)) && /RESULT: FAIL/.test(reportNovelCheck(r)),
    reportNovelCheck(r));
  const r2 = run({ chapters: { 'a.md': fenced('＊物語') }, dics: {} });
  check('辞書が 1 枚も無ければ fatal', !r2.ok && r2.fatal !== null && r2.fatal.includes(NOVEL_DIC_REL),
    JSON.stringify(r2));
}

log('\n== CLI の終了コード ==');
{
  const here = path.dirname(fileURLToPath(import.meta.url));
  const cli = (opts, tweak = () => {}) => withRepo(opts, (root) => {
    for (const name of ['novel-check.mjs', 'tutorial-check.mjs']) {
      writeFile(root, `book/tools/${name}`, fs.readFileSync(path.join(here, name), 'utf8'));
    }
    tweak(root);
    return spawnSync(process.execPath, [path.join(root, 'book/tools/novel-check.mjs')],
      { encoding: 'utf8', timeout: 60000 });
  });
  const ok = cli({ chapters: { 'a.md': fenced('＊物語') } });
  check('通れば exit 0 と RESULT: OK', ok.status === 0 && /RESULT: OK/.test(ok.stdout), `${ok.status} ${ok.stdout}`);
  const ng = cli({ chapters: { 'a.md': fenced('＊ちがう') } });
  check('問題があれば exit 1', ng.status === 1 && /RESULT: FAIL/.test(ng.stdout), `${ng.status} ${ng.stdout}`);
  const boom = cli({}, (root) => writeFile(root, NOVEL_GUIDE_REL, 'フォルダでなくファイル'));
  check('予期しない例外は exit 2', boom.status === 2, `${boom.status} ${boom.stderr}`);
}

log(`\n結果: ${passed} passed, ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
