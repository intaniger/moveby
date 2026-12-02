import { describe, expect, test } from "bun:test";
import { highlight } from "../src/lib/highlight.ts";

describe("highlight", () => {
  test("escapes markup in every token", () => {
    expect(highlight("a < b && c > d", "ts")).toBe("a &lt; b &amp;&amp; c &gt; d");
    expect(highlight('"<b>"', "ts")).toBe('<span class="t-str">&quot;</span>'.replace("&quot;", '"&lt;b&gt;"'));
  });

  test("a JSON string before a colon is a key", () => {
    expect(highlight('{ "a": "b" }', "json")).toBe('{ <span class="t-key">"a"</span>: <span class="t-str">"b"</span> }');
  });

  test("moveby keywords and comments", () => {
    expect(highlight("dynamic { x } // c", "moveby")).toBe(
      '<span class="t-kw">dynamic</span> { x } <span class="t-com">// c</span>',
    );
  });

  test("the shell prompt is its own token, and # starts a comment only in sh", () => {
    expect(highlight("$ npm i # go", "sh")).toBe(
      '<span class="t-prompt">$ </span><span class="t-kw">npm</span> i <span class="t-com"># go</span>',
    );
    expect(highlight("# go", "ts")).toBe("# go");
  });
});
