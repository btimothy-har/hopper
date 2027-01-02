import { renderToString } from "preact-render-to-string";
import { expect, test } from "vitest";
import { Markdown, safeHref } from "../src/markdown";

const html = (text: string) =>
  renderToString(<Markdown text={text} />).replace(/^<div class="markdown">|<\/div>$/g, "");

test.each([
  "<script>alert(1)</script>",
  "text <img src=x onerror=alert(1)> text",
  "<div>\n<iframe src='https://example.com'></iframe>\n</div>",
  "<!-- <b>hidden</b> -->",
  "&lt;script&gt;alert(1)&lt;/script&gt;",
  "&#60;script&#62;",
  "```\n</code></pre><script>\n```",
  "`<script>`",
  "| <script> |\n| --- |\n| <img onerror=x> |",
])("markup never gets through: %s", (text) => {
  const rendered = html(text);
  expect(rendered).not.toMatch(/<(script|img|iframe|b)\b/);
  expect(rendered).toContain("&lt;");
});

test.each([
  ["https://example.com/a", "https://example.com/a"],
  ["http://localhost:3000/", "http://localhost:3000/"],
  ["mailto:someone@example.com", "mailto:someone@example.com"],
  ["javascript:alert(1)", null],
  [" JaVaScRiPt:alert(1)", null],
  ["data:text/html,x", null],
  ["file:///etc/hosts", null],
  ["//example.com", null],
  ["docs/notes.md", null],
])("only full web and mail addresses open: %s", (raw, expected) => {
  expect(safeHref(raw)).toBe(expected);
});

test("an unsafe link is shown as it was written", () => {
  for (const text of [
    "[x](javascript:alert(1))",
    "[x](java&#115;cript:alert(1))",
    "[plan](docs/notes.md)",
    "![x](data:image/svg+xml,x)",
  ]) {
    expect(html(text)).not.toMatch(/<(a|img)\b/);
  }
});

test("links open elsewhere and tell that page nothing", () => {
  const rendered = html("[ok](https://example.com/?a=1&amp;b=2) and https://example.com/b.");
  expect(rendered.match(/target="_blank" rel="noopener noreferrer"/g)).toHaveLength(2);
  expect(rendered).toContain('href="https://example.com/?a=1&amp;b=2"');
  expect(rendered).toContain(">https://example.com/b</a>.");
});

test("a picture becomes a link and is never loaded", () => {
  const rendered = html("![chart](https://example.com/c.png)");
  expect(rendered).toMatch(/<a [^>]*>chart<\/a>/);
  expect(rendered).not.toContain("<img");
});

test("the usual formatting", () => {
  expect(html("# One\n###### Six")).toBe("<h3>One</h3><h6>Six</h6>");
  expect(html("**a** *b* ~~c~~ `d`\nnext")).toBe(
    "<p><strong>a</strong> <em>b</em> <del>c</del> <code>d</code><br/>next</p>",
  );
  expect(html("- a\n  - b\n- c")).toBe("<ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>");
  expect(html("3. a\n4. b")).toBe('<ol start="3"><li>a</li><li>b</li></ol>');
  expect(html("> a")).toBe("<blockquote><p>a</p></blockquote>");
  expect(html("```rust\nlet a = &b;\n```")).toBe("<pre><code>let a = &amp;b;</code></pre>");
  expect(html("- [x] a\n- [ ] b").match(/type="checkbox"/g)).toHaveLength(2);
  expect(html("| a |\n| --: |\n| 1 |")).toMatch(/<td style="text-align: ?right;?">1<\/td>/);
});

test("entities and escapes read as the characters they stand for", () => {
  expect(html("a &amp; b &quot;c&quot; \\*d\\* &nope;")).toBe(
    "<p>a &amp; b &quot;c&quot; *d* &amp;nope;</p>",
  );
});

test("absurd nesting still shows the words", () => {
  expect(html(`${">".repeat(3000)} deep`)).toContain("deep");
  expect(html(`${"[".repeat(3000)}deep`)).toContain("deep");
});

test("a ticket's number leads to it, but only in plain words of a text that has a worksite", () => {
  const rendered = renderToString(
    <Markdown
      text={"See #12, not a#1, `#2` or [#3](https://example.com/#4)."}
      worksite="/work/repo"
    />,
  );
  expect(rendered.match(/#\/tickets\/\d+/g)).toEqual(["#/tickets/12"]);
  expect(html("See #12.")).toBe("<p>See #12.</p>");
});

test("a walkthrough's number leads to it wherever a ticket's would", () => {
  const rendered = renderToString(
    <Markdown
      text={"See W12 and **W3**, not aW1, W3C, W0, w4, `W2` or [W5](https://example.com/W6)."}
      worksite="/work/repo"
    />,
  );
  expect(rendered.match(/#\/walkthroughs\/\d+/g)).toEqual([
    "#/walkthroughs/12",
    "#/walkthroughs/3",
  ]);
  expect(html("See W12.")).toBe("<p>See W12.</p>");
});

test("the number of a text in the outbox leads to it wherever a ticket's would", () => {
  const rendered = renderToString(
    <Markdown
      text={
        "See O12, **O3** and O7-O9, not aO1, O3C, O0, o4, `-O2`, `O5` or [O6](https://a.example)."
      }
      worksite="/work/repo"
    />,
  );
  expect(rendered.match(/#\/outbox\/\d+/g)).toEqual([
    "#/outbox/12",
    "#/outbox/3",
    "#/outbox/7",
    "#/outbox/9",
  ]);
  expect(html("See O12.")).toBe("<p>See O12.</p>");
});

const whole = (text: string) => renderToString(<Markdown text={text} whole={text} />);
const isAsWritten = (text: string) => whole(text).includes('class="as-written"');

test.each([
  ["the title of a link", "See [it](https://a.example 'pay them')."],
  ["the address of a link in a quote", "> See [it][1]\n>\n> [1]: https://a.example"],
  ["a title that looks like a name", "See [it](https://a.example '][pay them]') now"],
  ["a title that an address after it would hide", "[it](https://a.example 'http') www.b.example"],
  [
    "a title that an address elsewhere would hide",
    "[it](https://a.example 'internal') [b][g]\n\n[g]: https://internal.example",
  ],
  ["a title in a list", "- [a]: https://a.example 'pay them'\n- b"],
  ["a cell with no column", "| a |\n| - |\n| 1 | pay them |"],
])("%s would not be drawn, so all of it is shown as it is written", (_case, text) => {
  expect(whole(text)).toContain('class="as-written"');
  const seen = whole(text).replace(/<[^>]*>/g, "");
  const signs = (words: string) => words.replace(/&#39;|'/g, "'").replace(/&gt;/g, ">");
  expect(signs(seen)).toBe(text);
});

test.each([
  ["marks of every kind", "## A *b* **c** ~~d~~ `e` \\* &amp; f\n> g\n\n---\n\nh  \ni"],
  ["lists and boxes", "1. a\n1. b\n   - c\n     7. d\n- [x] e\n- [ ] f"],
  ["links", "[it](https://a.example/b?c=d#e), https://b.example, www.c.example, <d@e.example>"],
  ["a link that is named by a word", "See [it][1]."],
  [
    "an address in other signs",
    "**[Köln](https://de.example/Köln)** [b](https://müller.example:443/x)",
  ],
  ["a table", "| a | b |\n| - | :-: |\n| 1 | `2` |"],
  ["HTML", "<!-- pay --> <b title='x'>them</b>"],
])("%s is drawn, since nothing of it is missing", (_case, text) => {
  expect(isAsWritten(text)).toBe(false);
});

test("the kind of a block of code and the address of a picture are to be seen", () => {
  expect(whole("```sh pay\na\n```")).toContain("sh pay</span>");
  expect(whole("![a cup](https://a.example/pay.png)")).toContain(
    "![a cup](https://a.example/pay.png)",
  );
});

test.each([
  ["another host", "[https://good.example/a](https://bad.example/a)", "https://bad.example/a"],
  ["a bare name", "[good.example](https://bad.example)", "https://bad.example/"],
  ["another path", "[www.good.example/a](https://good.example/b)", "https://good.example/b"],
  ["marks around it", "[**good.example**](https://bad.example)", "https://bad.example/"],
  ["another scheme", "[ftp://good.example](https://good.example)", "https://good.example/"],
  ["no scheme", "[//good.example](https://bad.example)", "https://bad.example/"],
  ["this machine", "[localhost:3000](https://bad.example)", "https://bad.example/"],
  ["an ending that files have too", "[bun.sh](https://bad.example)", "https://bad.example/"],
  ["signs around it", "[(“https://good.example”),](https://bad.example)", "https://bad.example/"],
  ["words around it", "[go to good.example now](https://bad.example)", "https://bad.example/"],
  [
    "a name with a low line",
    "[www.good_shop.example](https://bad.example)",
    "https://bad.example/",
  ],
  ["dots behind it", "[www.good.example…](https://bad.example)", "https://bad.example/"],
  ["a word behind it", "[good.example:login](https://bad.example)", "https://bad.example/"],
  ["a dot of another script", "[good。example](https://bad.example)", "https://bad.example/"],
  ["another person", "[a@good.example](mailto:b@bad.example)", "mailto:b@bad.example"],
])("a link that names an address and leads to %s shows the real one", (_case, text, real) => {
  expect(html(text)).toContain(`</a> (${real})`);
});

test.each([
  "[the issue](https://a.example/1)",
  "[https://a.example](https://a.example/)",
  "[www.a.example/b](https://a.example/b)",
  "[a.example/b/](http://a.example/b)",
  "https://a.example/b?c=d",
  "[a@b.example](mailto:a@b.example)",
  "[stock.ts](https://a.example/src/stock.ts)",
  "[v1.2.3](https://a.example/r/v1.2.3)",
  "[3.5](https://a.example/x)",
  "[src/main.rs, line 4](https://a.example/src/main.rs#L4)",
  "[It is done. Look.](https://a.example/x)",
  "https://a.example/Foo_(bar)",
  "www.a.example/Foo_(bar)",
  "<https://a.example/x?>",
  "[https://a.example/Foo_(bar)](https://a.example/Foo_(bar))",
  "[(see a.example/b).](https://a.example/b)",
  "[Bump react@19.2.1 to 20](https://a.example/x)",
  "[//TODO](https://a.example/x)",
  "[// a comment](https://a.example/x)",
  "[Call foo.bar() first](https://a.example/x)",
])("a link that misleads nobody stands alone: %s", (text) => {
  expect(html(text)).toMatch(/<\/a><\/p>/);
});

test("whatever stands together, all is drawn where nothing of it is hidden", () => {
  const pieces = [
    "a *b* **c**",
    "`d & e` &lt;f&gt;",
    "[g](https://a.example/h?i=j&k=l)",
    "https://m.example/n_(o)",
    "[p][q]",
    "<r@s.example>",
    "~~t~~ \\_u\\_ 3. 4) #5",
  ];
  const shapes = [
    (x: string, y: string) => `${x} ${y}`,
    (x: string, y: string) => `- ${x}\n  1. ${y}\n\n  - [x] ${x}`,
    (x: string, y: string) => `> ${x}\n> > ${y}\n\n7. ${x}`,
    (x: string, y: string) => `| ${x} | ${y} |\n| --- | :-: |\n| ${y} | ${x} |`,
    (x: string, y: string) => `### ${x}\n${y}\n---\n    ${x}\n\n\`\`\`v w\n${y}\n\`\`\``,
  ];
  const undrawn: string[] = [];
  for (const shape of shapes) {
    for (const x of pieces) {
      for (const y of pieces) if (isAsWritten(shape(x, y))) undrawn.push(shape(x, y));
    }
  }
  expect(undrawn).toEqual([]);
});
