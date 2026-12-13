import { defineHandler } from 'void'

const BODY = `# Python Anything

> Rewrite an app in Rust one piece at a time, checked against the original at every step. Python Anything records what the original code does (returns, errors, side effects, HTTP responses), then replays every recorded case against the Rust port. A passing gate means the configured checks passed. Review accepted differences, known failures, skipped cases and fallback separately. The CLI is free and open source (MIT). Verified on real code in TypeScript/JavaScript, Python, Go, Ruby, Java, C, C# and PHP; tested on fixtures in Kotlin, PowerShell and Swift.

## Install

- npm: \`npm install -g python-anything\`
- cargo: \`cargo install python-anything\`
- Then: \`python-anything setup\` registers the MCP server and the workflow skill with Claude Code, Codex, Cursor, Gemini CLI and OpenCode.

## Prompt for a coding agent

Install Python Anything (npm i -g python-anything, or cargo install python-anything) and run python-anything setup. Then run python-anything go -- <the slow command of this app>, and port the function it picks by following TASK.md. Run diff and gate, report exceptions and review any fallback before rollout. Work on a copy with a test database, since recording runs the real code.

## Main commands

- \`python-anything go\`: profile a real run and port the slow part end to end
- \`python-anything record <crate>\`: record what the original returns, throws and does
- \`python-anything diff <crate>\`: replay every recorded case against the port
- \`python-anything gate <crate>\`: fail ports with copied answers, unsafe code or missing tests
- \`python-anything app lift\`: turn a whole server into one Rust binary

## Docs

- [Full documentation in one file](https://rustanything.ai/llms-full.txt)
- [Quick start](https://rustanything.ai/docs/introduction/quick-start)
- [Install](https://rustanything.ai/docs/introduction/install)
- [Set up your agent](https://rustanything.ai/docs/introduction/agents)
- [The loop](https://rustanything.ai/docs/concepts/the-loop)
- [Languages](https://rustanything.ai/docs/languages/overview)
- [CLI reference](https://rustanything.ai/docs/reference/cli)
- [Port a whole app](https://rustanything.ai/docs/whole-apps/overview)
- [Porting guide](https://rustanything.ai/docs/guides/porting)
- [Rollout](https://rustanything.ai/docs/guides/rollout)

## Optional Pro service

[Pro](https://rustanything.ai/pro) adds a hosted crate index, recipes and private skills. Local verification works without a subscription. [Configure the MCP client](https://rustanything.ai/pro/setup) locally and keep the license key out of chat.

## Measured results

- Prettier took 128.6 s and the port took 6.9 s for 2,360 covered files with byte-identical output. Across the full 17,224-case CLI recording, 7.9% fell back to Prettier.
- json-server lifted to one Rust binary: 74 MB to 3.5 MB idle memory, 514/514 HTTP cases matching at 0% fallback

[Read the evidence and limits](https://rustanything.ai/verify)

## Links

- Source: https://github.com/erkamyaman/rust-anything
- npm: https://www.npmjs.com/package/python-anything
- crates.io: https://crates.io/crates/python-anything
- Contact: hello@rustanything.ai
`

export const GET = defineHandler((c) => c.text(BODY))
