// A small highlighter for the four languages the site shows. It splits the text into tokens, escapes
// each token, and wraps some in a span. A token that no rule names is plain text. The output is HTML:
// only this function writes tags, and it escapes everything else.
export type Language = 'ts' | 'json' | 'sh' | 'moveby';

const KEYWORDS: Record<Language, RegExp> = {
  ts: /^(import|export|type|interface|from|const|let|await|async|function|new|try|catch|if|instanceof|return|null|true|false|declare|number)$/,
  json: /^(null|true|false)$/,
  sh: /^(npm|npx|moveby|bun)$/,
  moveby: /^(dynamic|using|out|field|let|in|if|then|else|import|from|move|as|with|object|WHEN|interpolate|delta)$/
};

/** Comment, string, number, word, shell prompt, or any one other character. */
const TOKEN = /(\/\/[^\n]*|#[^\n]*)|("(?:[^"\\\n]|\\.)*")|(\b\d+(?:\.\d+)?\b)|([A-Za-z_][A-Za-z0-9_]*)|(^\$ )|([\s\S])/gm;

function escapeHtml(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function span(kind: string, text: string): string {
  return `<span class="t-${kind}">${escapeHtml(text)}</span>`;
}

export function highlight(code: string, language: Language): string {
  let out = '';
  for (const match of code.matchAll(TOKEN)) {
    const [, comment, string, number, word, prompt, other] = match;
    if (comment !== undefined) {
      // `#` starts a comment in a shell line only.
      out += comment.startsWith('#') && language !== 'sh' ? escapeHtml(comment) : span('com', comment);
    } else if (string !== undefined) {
      // A JSON string followed by a colon is a key.
      const after = code.slice(match.index + string.length);
      out += span(language === 'json' && /^\s*:/.test(after) ? 'key' : 'str', string);
    } else if (number !== undefined) {
      out += span('num', number);
    } else if (word !== undefined) {
      out += KEYWORDS[language].test(word) ? span('kw', word) : escapeHtml(word);
    } else if (prompt !== undefined) {
      out += span('prompt', prompt);
    } else {
      out += escapeHtml(other!);
    }
  }
  return out;
}
