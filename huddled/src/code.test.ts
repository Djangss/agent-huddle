import { test } from "node:test";
import assert from "node:assert/strict";
import { esc, paint, paintRisky } from "./code.ts";
import { md } from "./md.ts";

const bare = (h: string) => h.replace(/<\/?(?:span|mark)[^>]*>/g, "");
const of = (kind: string, code: string, tag = "bash") => [...paint(code, tag).matchAll(new RegExp(`<span class="t-${kind}">(.*?)</span>`, "gs"))].map((m) => m[1]);

test("the text never changes and stays escaped", () => {
  const samples = [
    "", "$", "\\", "`", 'echo "unclosed $HOME', "echo 'unclosed", "cat <<EOF\nit's <b>\nEOF\nls", "cat <<EOF\nno end", "a $(b `c` ) ) ( <(d) ${x", "x=$(date) ls 2>&1 | tail -5 # <i>",
    "<script>alert('1')</script> & \"<b>\"", "select '<b>' -- it's\n/* open", '{"a<": [1, true, "<b>"]}', "fn f<'a>(x: &'a str) // don't", "const a = `x\n${1}`; /* open",
  ];
  for (const s of samples) for (const l of ["bash", "sql", "json", "rs", "ts", "py", "css", "text", "markdown", "", "constructor"]) assert.equal(bare(paint(s, l)), esc(s), `${l}: ${s}`);
  const long = "'\"$(".repeat(6000);
  assert.equal(paint(long, "bash"), esc(long));
});
test("command names: first word, after operators, prefixes and assignments", () => {
  assert.deepEqual(of("cmd", "cd a && npm run x | tail -5; ls || gh pr"), ["cd", "npm", "tail", "ls", "gh"]);
  assert.deepEqual(of("cmd", "A=1 B=\"x y\" C=$(date) sudo rm x\nls"), ["date", "sudo", "rm", "ls"]);
  assert.deepEqual(of("cmd", "$ git status"), ["git"]);
  assert.deepEqual(of("cmd", "! git status"), ["!", "git"]);
  assert.deepEqual(of("cmd", "make test 2>&1 | tail"), ["make", "tail"]);
  assert.deepEqual(of("cmd", "git log \\\n  main"), ["git"]);
  assert.deepEqual(of("cmd", "echo $(git rev-parse HEAD) done"), ["echo", "git"]);
});
test("flags, strings, variables, comments", () => {
  assert.deepEqual(of("flag", "gh x --limit=5 -s a-b"), ["--limit", "-s"]);
  assert.deepEqual(of("var", 'curl "$URL/api" $X'), ["$URL", "$X"]);
  assert.deepEqual(of("com", "echo a#b; rm x # note"), ["# note"]);
  assert.deepEqual(of("com", "# note\nrm -rf x"), ["# note"]);
  assert.deepEqual(of("cmd", "# note\nrm -rf x"), ["rm"]);
});
test("operators, subcommands, paths and numbers", () => {
  assert.deepEqual(of("op", "a && b || c | d; e > f 2>&1 &"), ["&amp;&amp;", "||", "|", ";", "&gt;", "2&gt;&amp;1", "&amp;"]);
  assert.deepEqual(of("op", "x $(y) <(z)"), ["$(", ")", "&lt;", "(", ")"]);
  assert.deepEqual(of("sub", "git push origin main && gh pr create -t x; cd push"), ["push", "pr", "create"]);
  assert.deepEqual(of("sub", "git -C ../a status"), ["status"]);
  assert.deepEqual(of("sub", "gh --help x.y pr"), []);
  assert.deepEqual(of("path", "cat src/a.rs ~/b README.md --out=/tmp/x https://x.dev main"), ["src/a.rs", "~/b", "README.md", "/tmp/x", "https://x.dev"]);
  assert.deepEqual(of("num", "head -n 20"), ["20"]);
});
test("a heredoc body is text, the command after it is a command", () => {
  assert.deepEqual(of("cmd", "cat > f <<'EOF'\nrm it's\nEOF\nls"), ["cat", "ls"]);
});
test("SQL, JSON and other languages", () => {
  assert.deepEqual(of("cmd", "SELECT id from t where n = 'from'", "sql"), ["SELECT", "from", "where"]);
  assert.deepEqual(of("flag", '{"a": "b"}', "json"), ["&quot;a&quot;"]);
  assert.deepEqual(of("com", "see https://x.dev // yes", "ts"), ["// yes"]);
  assert.deepEqual(of("str", "don't 'a' it's", "ts"), ["&#39;a&#39;"]);
  assert.deepEqual(of("com", "color: #fff", "css"), []);
});
test("diff: added, removed, hunk and file header lines", () => {
  const d = "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old <b>\n--- sql note\n+new\n same";
  assert.equal(bare(paint(d, "diff")), esc(d));
  assert.deepEqual(of("del", d, "diff"), ["-old &lt;b&gt;", "--- sql note"]);
  assert.deepEqual(of("add", d, "diff"), ["+new"]);
  assert.deepEqual(of("flag", d, "diff"), ["@@ -1 +1 @@"]);
});
test("md: only a block over 20 lines is cut, its button outside the copied text", () => {
  const block = (n: number) => md("```\n" + Array(n).fill("x").join("\n") + "\n```");
  assert.doesNotMatch(block(20), /fold|cut/);
  assert.match(block(21), /^<div class="code cut">.*<\/pre><button class="fold"[^>]*>Show all 21 lines<\/button><\/div>$/s);
});
test("md: tagged fences are colored and wrap, a label only on longer ones, untagged ones stay as they were", () => {
  const one = md("```bash\ngit push\n```");
  assert.match(one, /^<div class="code wrap">.*<span class="t-cmd">git<\/span> <span class="t-sub">push<\/span><\/code>/);
  assert.doesNotMatch(one, /class="lang"/);
  assert.match(md("```bash\nls\npwd\n```"), /<span class="lang">bash<\/span>/);
  assert.match(md("```text\na <b\n```"), /^<div class="code"><button.*<pre><code>a &lt;b<\/code>/);
  assert.match(md("```sh\n\"&<\"\n```"), /<span class="t-str">&quot;&amp;&lt;&quot;<\/span>/); // escaped once
  assert.ok(!md('```"><img src=x>\na\nb\n```').includes("<img"));
});
test("risky part: red across tokens, any case and spacing, to the end of the word; text unchanged", () => {
  const red = (c: string, r: string[]) => {
    const html = paintRisky(c, r);
    assert.equal(bare(html), esc(c));
    return [...html.matchAll(/<mark class="t-risk">(.*?)<\/mark>/gs)].map((m) => m[1]).join("");
  };
  assert.equal(red("cd a && rm -rf b; ls", ["rm -r"]), "rm -rf");
  assert.equal(red("echo '<b>' &&\nGIT  reset --hard; ls", ["git reset --hard"]), "GIT  reset --hard");
  assert.equal(red('psql -c "DROP TABLE a" && rm -r x', ["drop table", "rm -r"]), "DROP TABLErm -r");
  assert.equal(red("cat x > /dev/sda", ["> /dev/sd"]), "&gt; /dev/sda");
  assert.equal(paintRisky("ls -l", []), paint("ls -l", "bash"));
});
