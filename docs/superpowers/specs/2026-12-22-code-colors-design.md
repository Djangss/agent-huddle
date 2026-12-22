# Colors for commands and short code

## Why

Code in agent replies is plain grey text, and long commands scroll sideways. Colors and wrapping make a command readable at a glance. In a sample of 308 code blocks from real replies, 62% were bash, 77% were one line and 46% had a line over 60 columns.

## Goals

- Color fenced code blocks that carry a language tag, wherever `md()` renders them.
- Color Bash commands in the permission card and in the turn's steps.
- Wrap long lines instead of scrolling them.

## Non-goals

- Diffs in Changes and files in the reader. They hold full source files and would need a real highlighting library.
- Inline `code`, command output, language detection, a theme setting.

## Must not happen

- The text changes: Copy and Run must give exactly what the agent wrote.
- Unescaped agent text reaches the page.

## Approaches considered

1. **Own small tokenizer (chosen).** No dependency, and it colors command names (`git`, `gh`), which matter most in one-liners. Unusual syntax can get a wrong color.
2. **highlight.js.** Real grammars, but 47 KB minified for 6 languages, and it leaves `git`, `gh`, `npm` and `curl` plain. The better choice if diffs and files are ever colored.
3. **Layout only.** Wrapping and labels without colors. Does not meet the request.

## Design

- **`huddled/src/code.ts` (new):** `paint(text, lang)` takes raw text and returns escaped HTML with `<span class="t-…">` around tokens. The escape function moves here from `md.ts`, so there is one copy.
- **Languages:** bash (`sh`, `shell`, `zsh`, `fish`), SQL and JSON. Other tagged code gets strings, numbers and comments only. Untagged, `text`, `console` and `markdown` blocks stay plain.
- **Bash command name:** the first word of a command, also after `|`, `&&`, `||`, `;`, a new line, `sudo`, or a leading `VAR=value`.
- **`md.ts`:** keeps the fence's language tag and passes the block's raw lines to `paint`.
- **`Perm.svelte`, `Steps.svelte`, `Chapter.svelte`** (its action list on the desktop page): call `paint(…, "bash")` when the tool is Bash. Everything else stays as it is, including the red border on risky commands.
- **Wrapping:** tagged blocks wrap. Untagged, `text`, `console` and `diff` blocks keep scrolling, because they often hold ASCII diagrams or aligned output.
- **Label:** a small language name on tagged blocks of two lines or more. One-liners get none, so they stay one line high.
- **Colors:** command and keyword lime, subcommand green, operator (`&&`, `|`, `>`, `;`) pink, path periwinkle, flag blue, string amber, variable teal, number violet, comment grey. Defined once in `app.css`, readable on the existing dark backgrounds.
- **Diffs in replies:** `diff` and `patch` blocks get green and red lines, and keep scrolling.
- **Long blocks:** over 20 lines, a block shows its first 15 and a button for the rest. Copy takes the whole block.
- **Limits:** a cut-off command (an unclosed quote) must still render. Blocks over 20,000 characters stay plain.

## Tests

`code.test.ts`: the text without tags equals the escaped input for every sample, HTML in code stays escaped, command names after pipes and `&&`, unclosed quote, unknown language. The existing `md.test.ts` keeps passing.

## Left to the builder

Exact color values, label position, token class names.
