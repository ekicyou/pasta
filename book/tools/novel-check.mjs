// novel-check.mjs — ノベルの部の章の作例 → hello-novel の辞書の片方向の照合。

import fs from 'node:fs';
import path from 'node:path';
import {
  REPO_ROOT,
  extractPastaBlocks,
  normalizeForCompare,
  isExcerptOf,
  findIndentedFences,
} from './tutorial-check.mjs';

export const NOVEL_GUIDE_REL = 'book/src/novel';
export const NOVEL_DIC_REL = 'crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/dic';
export const SKIP_MARKER = '<!-- novel-check: 説明用 -->';

/**
 * @typedef {'not-in-dic' | 'indented-fence' | 'attributed-fence' | 'orphan-skip-marker'} NovelProblemReason
 * @typedef {object} NovelProblem
 * @property {string} chapter
 * @property {number | null} block 章の中の何番目の pasta ブロックか（1 から）。抽出されないフェンスと宙に浮いた印は null
 * @property {string} head
 * @property {NovelProblemReason} reason
 * @property {string | null} nearest
 * @property {number | null} firstDiff
 * @typedef {object} NovelCheckResult
 * @property {boolean} ok
 * @property {string | null} fatal
 * @property {number} chapters
 * @property {number} blocks
 * @property {number} skipped
 * @property {NovelProblem[]} problems
 */

const listFiles = (dir, ext) => fs.existsSync(dir)
  ? fs.readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(ext))
    .map((e) => e.name)
    .sort()
  : [];

function nearestDic(dics, block) {
  const want = normalizeForCompare(block).split('\n');
  let best = { nearest: null, firstDiff: null, run: 0 };
  if (want.join('') === '') return best;
  for (const [name, content] of dics) {
    const lines = normalizeForCompare(content).split('\n');
    lines.forEach((line, start) => {
      if (line !== want[0]) return;
      let run = 1;
      while (run < want.length && lines[start + run] === want[run]) run++;
      if (run > best.run) best = { nearest: name, firstDiff: run + 1, run };
    });
  }
  return best;
}

function skipMarks(markdown) {
  const lines = markdown.split('\n').map((l) => l.replace(/\r$/, ''));
  const skip = new Set();
  const orphans = [];
  lines.forEach((line, i) => {
    if (line.trimEnd() !== SKIP_MARKER) return;
    const next = lines[i + 1];
    if (next !== undefined && /^`{3,}pasta[^\S\r\n]*$/.test(next)) {
      skip.add(extractPastaBlocks(lines.slice(0, i).join('\n')).length);
    } else {
      orphans.push(next ?? '');
    }
  });
  return { skip, orphans };
}

/** @returns {NovelCheckResult} */
export function runNovelCheck(repoRoot = REPO_ROOT) {
  const empty = { ok: false, chapters: 0, blocks: 0, skipped: 0, problems: [] };
  const guideDir = path.resolve(repoRoot, NOVEL_GUIDE_REL);
  const dicDir = path.resolve(repoRoot, NOVEL_DIC_REL);
  if (!fs.existsSync(guideDir)) {
    return { ...empty, fatal: `ノベルの部の章のフォルダが見つからない: ${NOVEL_GUIDE_REL}` };
  }
  const dicNames = listFiles(dicDir, '.pasta');
  if (dicNames.length === 0) {
    return { ...empty, fatal: `照らす辞書が無い: ${NOVEL_DIC_REL}/*.pasta` };
  }
  const dics = new Map(dicNames.map((n) => [n, fs.readFileSync(path.join(dicDir, n), 'utf8')]));
  const chapterNames = listFiles(guideDir, '.md');

  const problems = [];
  let blocks = 0;
  let skipped = 0;
  for (const name of chapterNames) {
    const chapter = `${NOVEL_GUIDE_REL}/${name}`;
    const markdown = fs.readFileSync(path.join(guideDir, name), 'utf8');
    const { skip, orphans } = skipMarks(markdown);
    extractPastaBlocks(markdown).forEach((block, i) => {
      if (skip.has(i)) {
        skipped++;
        return;
      }
      blocks++;
      if ([...dics.values()].some((dic) => isExcerptOf(dic, block))) return;
      const { nearest, firstDiff } = nearestDic(dics, block);
      problems.push({
        chapter, block: i + 1, head: normalizeForCompare(block).split('\n')[0],
        reason: 'not-in-dic', nearest, firstDiff,
      });
    });
    for (const { head, reason } of findIndentedFences(markdown)) {
      problems.push({ chapter, block: null, head, reason, nearest: null, firstDiff: null });
    }
    for (const head of orphans) {
      problems.push({ chapter, block: null, head, reason: 'orphan-skip-marker', nearest: null, firstDiff: null });
    }
  }
  return { ok: problems.length === 0, fatal: null, chapters: chapterNames.length, blocks, skipped, problems };
}

export function reportNovelCheck(result) {
  const out = ['novel-check (ノベルの部の作例 → hello-novel の辞書)'];
  if (result.fatal) {
    out.push(`  FATAL: ${result.fatal}`, 'RESULT: FAIL');
    return out.join('\n');
  }
  out.push(`  章: ${result.chapters} 枚`);
  out.push(`  照らした pasta ブロック: ${result.blocks} 件（説明用で外した: ${result.skipped} 件）`);
  for (const p of result.problems) {
    const where = p.block === null ? `「${p.head}」` : `ブロック ${p.block}「${p.head}」`;
    let line = `PROBLEM  ${p.chapter}  ${where} [${p.reason}]`;
    if (p.reason === 'not-in-dic') {
      line += p.nearest === null
        ? '  近い辞書: なし'
        : `  近い辞書: ${p.nearest}（ブロックの ${p.firstDiff} 行目から違う）`;
    }
    out.push(line);
  }
  if (result.ok) {
    out.push('RESULT: OK（章の pasta ブロックはすべて、見本の辞書の全体か連続した抜き出し）');
  } else {
    out.push('RESULT: FAIL');
    out.push(`  対処: 章の側を ${NOVEL_DIC_REL} の辞書に合わせる。説明用の作例は開きの直前の行に ${SKIP_MARKER} を置く。`);
  }
  return out.join('\n');
}

if (process.argv[1] && import.meta.url.endsWith(path.basename(process.argv[1]))) {
  try {
    const result = runNovelCheck(REPO_ROOT);
    console.log(reportNovelCheck(result));
    process.exit(result.ok ? 0 : 1);
  } catch (e) {
    console.error(`novel-check failed: ${e && e.stack ? e.stack : e}`);
    process.exit(2);
  }
}
