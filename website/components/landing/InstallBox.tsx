import useCopy from '../useCopy'
import type { Messages } from '../../lib/messages/en'
import { useState } from 'react'
import { CheckIcon, CopyIcon } from '../site/icons'
import Hl from '../Hl'
import { CARGO_INSTALL } from '../../lib/site'

export default function InstallBox({ ui, agent }: { ui: Messages['ui']; agent: [string, string] }) {
  const OPTIONS = [
    { key: 'cargo', label: 'cargo', lines: [CARGO_INSTALL, 'python-anything doctor'] },
    { key: 'agent', label: 'agent', lines: agent.map((line) => line.replace('cargo install python-anything', CARGO_INSTALL)) },
  ]
  const [tab, setTab] = useState('cargo')
  const current = OPTIONS.find((o) => o.key === tab) ?? OPTIONS[0]
  const { copy, copied, failed } = useCopy(current.lines.join('\n'))
  return (
    <div className="panel">
      <div className="titlebar" role="group" aria-label={ui.installWith}>
        {OPTIONS.map((o) => (
          <button
            key={o.key}
            type="button"
            aria-pressed={tab === o.key}
            onClick={() => setTab(o.key)}
            className={`whitespace-nowrap rounded-md px-2.5 py-1 font-mono text-xs ${tab === o.key ? 'bg-white/10 text-[var(--screen-fg)]' : 'text-[#8c959c] hover:text-[var(--screen-fg)]'}`}
          >
            {o.label}
          </button>
        ))}
        <button
          type="button"
          onClick={copy}
          className="ms-auto inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-xs text-[#8c959c] hover:text-[var(--screen-fg)]"
          title={ui.copyInstall}
        >
          {copied ? <CheckIcon className="text-[#63c3a7]" /> : <CopyIcon />}
          <span className="swap-label" aria-live="polite">
            <span aria-hidden={copied} data-on={!copied}>
              {ui.copy}
            </span>
            <span aria-hidden={!copied} data-on={copied}>
              {ui.copied}
            </span>
          </span>
        </button>
      </div>
      {failed && (
        <p className="px-4 pt-3 text-sm" role="status" lang="en">
          Select the commands and copy them manually.
        </p>
      )}
      <div className="py-2">
        {current.lines.map((l) => (
          <div key={l} className="copy-line">
            <span className="prompt">{tab === 'agent' ? '>' : '$'}</span>
            <code>
              <Hl code={l} />
            </code>
          </div>
        ))}
      </div>
    </div>
  )
}
