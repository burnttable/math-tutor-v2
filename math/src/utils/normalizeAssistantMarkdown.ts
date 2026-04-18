/**
 * Normalizes model output so remark-math + KaTeX can render it.
 * Bare \\begin{...} / \\end{...} blocks are not math unless wrapped in $$...$$.
 */

const DISPLAY_ENVIRONMENTS = [
  "align*",
  "align",
  "equation*",
  "equation",
  "gather*",
  "gather",
  "multline*",
  "multline",
] as const;

function countDoubleDollarDelimitersBefore(text: string, index: number): number {
  const prefix = text.slice(0, index);
  return (prefix.match(/\$\$/g) ?? []).length;
}

/** True if this index sits inside an unclosed $$ … $$ block (ignores code fences). */
function isInsideDollarDisplayBlock(text: string, index: number): boolean {
  return countDoubleDollarDelimitersBefore(text, index) % 2 === 1;
}

function findMatchingEndEnvironment(
  text: string,
  afterOpeningBegin: number,
  envName: string,
): number {
  const beginPat = `\\begin{${envName}}`;
  const endPat = `\\end{${envName}}`;
  let depth = 0;
  let i = afterOpeningBegin;
  while (i < text.length) {
    const b = text.indexOf(beginPat, i);
    const e = text.indexOf(endPat, i);
    if (e === -1) return -1;
    if (b !== -1 && b < e) {
      depth++;
      i = b + beginPat.length;
    } else {
      if (depth === 0) return e;
      depth--;
      i = e + endPat.length;
    }
  }
  return -1;
}

function wrapBareLatexEnvironments(md: string): string {
  let out = md;
  for (const envName of DISPLAY_ENVIRONMENTS) {
    const beginPat = `\\begin{${envName}}`;
    let searchFrom = 0;
    while (searchFrom < out.length) {
      const idx = out.indexOf(beginPat, searchFrom);
      if (idx === -1) break;
      if (isInsideDollarDisplayBlock(out, idx)) {
        searchFrom = idx + beginPat.length;
        continue;
      }
      const endIdx = findMatchingEndEnvironment(out, idx + beginPat.length, envName);
      if (endIdx === -1) break;
      const endPat = `\\end{${envName}}`;
      const afterEnd = endIdx + endPat.length;
      const block = out.slice(idx, afterEnd);
      const wrapped = `\n$$\n${block}\n$$\n`;
      out = out.slice(0, idx) + wrapped + out.slice(afterEnd);
      searchFrom = idx + wrapped.length;
    }
  }
  return out;
}

function convertLatexBracketDisplayMath(md: string): string {
  let out = "";
  let i = 0;
  while (i < md.length) {
    const open = md.indexOf("\\[", i);
    if (open === -1) {
      out += md.slice(i);
      break;
    }
    out += md.slice(i, open);
    if (isInsideDollarDisplayBlock(md, open)) {
      out += "\\[";
      i = open + 2;
      continue;
    }
    const close = md.indexOf("\\]", open + 2);
    if (close === -1) {
      out += md.slice(open);
      break;
    }
    const inner = md.slice(open + 2, close).trim();
    out += `\n$$\n${inner}\n$$\n`;
    i = close + 2;
  }
  return out;
}

/**
 * Apply bracket display math first so environments inside `\\[...\\]` stay one block.
 */
export function normalizeAssistantMarkdown(md: string): string {
  let out = convertLatexBracketDisplayMath(md);
  out = wrapBareLatexEnvironments(out);
  return out;
}
