import Navbar from '../../components/site/Navbar' with { island: 'load' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'load' }
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

const LOCALE = 'en'

export default function ProSetup() {
  const m = messages(LOCALE)
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/pro/setup" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <div className="px-5 pt-12 pb-20 sm:px-8 sm:pt-16">
        <main id="main-content" className="mx-auto max-w-3xl outline-none" tabIndex={-1}>
          <h1 className="font-display text-3xl font-semibold tracking-[-0.02em] sm:text-4xl">
            Set up Python Anything Pro
          </h1>
          <p className="mt-4 text-muted">
            Connect your agent to the hosted MCP server. Your license key authenticates requests to Python Anything Pro.
          </p>

          <div className="mt-10">
            <SetupGuide />
          </div>

          <section aria-labelledby="help-title" className="mt-10 border-t border-line pt-8">
            <h2 id="help-title" className="text-lg font-semibold">
              Stuck?
            </h2>
            <ul className="mt-2 space-y-2 text-sm text-muted">
              <li>
                <strong className="text-fg">Unauthorized?</strong> Check that your subscription is active and the client
                can read your key. An app opened from a desktop shortcut may have a different environment from your
                terminal.
              </li>
              <li>
                <strong className="text-fg">Missing server?</strong> Check the client configuration and restart the
                client. The free CLI’s local server is separate from the hosted Pro server.
              </li>
              <li>
                For help, send your client name and the error message without your key to{' '}
                <a className="underline hover:text-fg" href="mailto:hello@rustanything.ai">
                  hello@rustanything.ai
                </a>
                .
              </li>
              <li>
                <a className="underline hover:text-fg" href="/pro">
                  Back to Pro and billing
                </a>
              </li>
            </ul>
          </section>
        </main>
      </div>
      <Footer locale={LOCALE} />
    </div>
  )
}
