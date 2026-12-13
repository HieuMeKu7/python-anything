import { MCP_URL, PORTAL_URL } from '../../lib/pro'
import CopyButton from './CopyButton'

const NAME = 'python-anything-pro'
const CHECK = `Use ${NAME} to call crate_lookup for the npm package express. Show the tool result.`
const ENV = 'PYTHON_ANYTHING_PRO_KEY'
const ENV_NOTE = `Set ${ENV} to your key in the environment that starts the client. Restart the client from that environment. Keep the key out of shell history and project files.`

const clients = [
  {
    label: 'Claude Code',
    where: 'Run in your terminal (Bash or Zsh)',
    code: `claude mcp add --transport http --scope user ${NAME} \\\n  ${MCP_URL} \\\n  --header 'Authorization: Bearer \${PYTHON_ANYTHING_PRO_KEY}'`,
    note: `${ENV_NOTE} Keep the single quotes so the command saves the variable reference. Check /mcp in Claude Code.`,
  },
  {
    label: 'Codex',
    where: 'Run in your terminal',
    code: `codex mcp add ${NAME} --url ${MCP_URL} --bearer-token-env-var ${ENV}`,
    note: `${ENV_NOTE} Run codex mcp list to check that the server is enabled.`,
  },
  {
    label: 'Cursor',
    where: 'Merge into ~/.cursor/mcp.json',
    code: JSON.stringify(
      {
        mcpServers: { [NAME]: { url: MCP_URL, headers: { Authorization: 'Bearer ${env:PYTHON_ANYTHING_PRO_KEY}' } } },
      },
      null,
      2,
    ),
    note: `${ENV_NOTE} Keep other mcpServers entries. Check the server in Cursor’s MCP settings.`,
  },
  {
    label: 'VS Code',
    where: 'Merge into ~/.copilot/mcp-config.json on the host running Copilot',
    code: JSON.stringify(
      {
        mcpServers: {
          [NAME]: {
            type: 'http',
            url: MCP_URL,
            headers: { Authorization: 'Bearer ${PYTHON_ANYTHING_PRO_KEY}' },
            tools: ['*'],
          },
        },
      },
      null,
      2,
    ),
    note: `${ENV_NOTE} For VS Code with GitHub Copilot, set the variable on the host running Copilot. If COPILOT_HOME is set, use its mcp-config.json instead. Keep other mcpServers entries and start a new Copilot session.`,
  },
]

export default function SetupGuide() {
  return (
    <div className="space-y-9 text-muted [overflow-wrap:anywhere]">
      <section>
        <h2 className="text-xl font-semibold text-fg">1. Get your key from Polar</h2>
        <p className="mt-2">
          Use the key shown after checkout or open the{' '}
          <a className="text-fg underline underline-offset-4" href={PORTAL_URL}>
            customer portal
          </a>
          . Keep it out of chat, screenshots and support messages. The examples below contain only references to your
          key.
        </p>
      </section>
      <section>
        <h2 className="text-xl font-semibold text-fg">2. Configure your client locally</h2>
        <p className="mt-2">Choose your client. Keep the variable references in the examples as written.</p>
        <details className="my-4 text-sm">
          <summary className="cursor-pointer py-2 font-medium text-fg underline underline-offset-4">
            How to set the key in Bash or Zsh
          </summary>
          <p>
            Run this in a private terminal. Paste the key at the hidden prompt and press Enter. Launch the client from
            the same shell. Repeat in each new shell session.
          </p>
          <pre className="mt-3 rounded-md bg-screen p-4 text-screen-fg whitespace-pre-wrap">
            <code>{`printf 'Pro key: ' && IFS= read -rs PYTHON_ANYTHING_PRO_KEY && export PYTHON_ANYTHING_PRO_KEY && printf '\\n'`}</code>
          </pre>
        </details>
        <div className="mt-4 divide-y divide-line border-y border-line">
          {clients.map(({ label, where, code, note }) => (
            <details key={label} name="client" className="group">
              <summary className="flex cursor-pointer items-center justify-between py-4 font-medium text-fg hover:text-rust">
                {label}
                <span aria-hidden="true" className="group-open:rotate-45">
                  +
                </span>
              </summary>
              <p className="mb-3 text-sm leading-relaxed">{note}</p>
              <div className="mb-5 rounded-lg border border-line bg-screen text-screen-fg">
                <div className="flex flex-wrap items-center justify-between gap-x-3 border-b border-white/15 px-4 py-2 text-sm">
                  {where}
                  <CopyButton text={code} label={`Copy ${label} setup`} />
                </div>
                <pre className="p-4 font-mono text-sm leading-relaxed whitespace-pre-wrap">
                  <code>{code}</code>
                </pre>
              </div>
            </details>
          ))}
        </div>
      </section>
      <section>
        <h2 className="text-xl font-semibold text-fg">3. Check a real lookup</h2>
        <p className="mt-2">Ask your agent to run this prompt.</p>
        <div className="my-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line bg-card p-4 text-fg">
          <p className="min-w-[min(100%,16rem)] flex-1 font-mono text-sm leading-relaxed">{CHECK}</p>
          <CopyButton text={CHECK} label="Copy prompt" />
        </div>
        <p>
          Look for a successful <code>crate_lookup</code> call on <code>{NAME}</code> in the tool history. An answer
          from the model alone doesn’t confirm the connection.
        </p>
      </section>
    </div>
  )
}
