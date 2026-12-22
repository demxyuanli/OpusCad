const CJK = /[\u4e00-\u9fff]/;

export function wrapLabel(text: string, maxChars: number, maxLines = 4): string[] {
  const lines: string[] = [];
  let line = "";
  let word = "";

  const flush = () => {
    if (line.trim()) {
      lines.push(line.trim());
    }
    line = "";
  };

  const push = (value: string) => {
    if (line.length + value.length > maxChars) {
      flush();
    }
    line += value;
  };

  const flushWord = () => {
    if (!word) {
      return;
    }
    if (line.length + word.length > maxChars && line.trim()) {
      flush();
    }
    for (const char of word) {
      push(char);
    }
    word = "";
  };

  for (const char of text) {
    if (CJK.test(char)) {
      flushWord();
      if (line.length + 1 > maxChars) {
        flush();
      }
      line += char;
    } else if (char === " ") {
      flushWord();
      if (line && !line.endsWith(" ")) {
        push(" ");
      }
    } else {
      word += char;
    }
  }
  flushWord();
  flush();

  if (lines.length <= maxLines) {
    return lines;
  }
  const clipped = lines.slice(0, maxLines);
  clipped[maxLines - 1] = `${clipped[maxLines - 1].slice(0, Math.max(1, maxChars - 1))}…`;
  return clipped;
}
