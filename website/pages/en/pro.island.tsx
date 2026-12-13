import Navbar from '../../components/site/Navbar' with { island: 'load' }
import WaitlistForm from '../../components/pro/WaitlistForm' with { island: 'visible' }
import Pricing from '../../components/pro/Pricing' with { island: 'load' }
import { PRO, PORTAL_URL } from '../../lib/pro'
import LookupDemo from '../../components/pro/LookupDemo'
import Faq from '../../components/pro/Faq'
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

const LOCALE = 'en'
const link = 'text-fg underline underline-offset-4 hover:text-rust'

export default function Pro() {
  const m = messages(LOCALE)
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/pro" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <div className="px-5 pt-10 pb-16 sm:px-8 sm:pt-16">
        <main id="main-content" className="mx-auto max-w-6xl outline-none" tabIndex={-1}>
          <div className="grid items-center gap-9 lg:grid-cols-[1.05fr_1fr] lg:gap-14">
            <div>
              <p className="font-mono text-sm font-medium text-rust">Python Anything Pro</p>
              <h1 className="mt-4 max-w-xl font-display text-4xl leading-[1.07] font-semibold tracking-[-0.035em] text-balance sm:text-5xl lg:text-[3.5rem]">
                Find a Rust crate. See what changes.
              </h1>
              <p className="mt-5 max-w-xl text-lg leading-relaxed text-muted">
                Your coding agent can look up an npm or PyPI package, compare its behavior with a Rust alternative and
                get porting recipes through the hosted MCP server.
              </p>
              <div className="mt-7 flex flex-wrap items-center gap-x-5 gap-y-4">
                <a
                  href="#pricing-title"
                  className="rounded-md bg-rust px-5 py-3 font-semibold text-white hover:underline dark:text-[#160a04]"
                >
                  Compare plans
                </a>
                <span className="text-sm text-muted">
                  Pro costs ${PRO.monthly}/month or ${PRO.yearly}/year.
                </span>
              </div>
              <p className="mt-5 text-sm text-muted">
                Verification is free with the{' '}
                <a className={link} href="/docs/introduction/quick-start">
                  open-source CLI
                </a>
                . Already subscribed?{' '}
                <a href="/pro/setup" className={link}>
                  Set up Pro
                </a>
              </p>
            </div>
            <LookupDemo />
          </div>
          <Pricing />
          <div className="mt-12 grid items-start gap-x-16 border-t border-line lg:grid-cols-[1.8fr_1fr]">
            <Faq />
            <div className="mt-12 space-y-8 text-[15px] leading-relaxed text-muted">
              <section id="setup" aria-labelledby="after-title">
                <h2 id="after-title" className="font-display text-xl font-semibold text-fg">
                  After checkout
                </h2>
                <p className="my-3">
                  Get your license key from Polar. Configure your MCP client locally, then try a package lookup to
                  confirm access.
                </p>
                <div className="flex flex-wrap gap-x-5 gap-y-2">
                  <a href="/pro/setup" className={link}>
                    View setup steps
                  </a>
                  <a href={PORTAL_URL} className={link}>
                    Customer portal
                  </a>
                </div>
              </section>
              <section aria-labelledby="help-title">
                <h2 id="help-title" className="font-display text-xl font-semibold text-fg">
                  Questions about Pro?
                </h2>
                <p className="mt-3">
                  Python Anything is built by{' '}
                  <a className={link} href="/about">
                    Erkam Yaman
                  </a>
                  . For product or billing questions, email{' '}
                  <a className={link} href="mailto:hello@rustanything.ai">
                    hello@rustanything.ai
                  </a>
                  . Leave out your license key.
                </p>
              </section>
              <details id="sell" className="group border-t border-line pt-5">
                <summary className="flex cursor-pointer justify-between py-2 font-medium text-fg">
                  Interested in selling skills?{' '}
                  <span aria-hidden="true" className="group-open:rotate-45">
                    +
                  </span>
                </summary>
                <p className="mb-4 text-sm">Join the free seller waitlist for an email when submissions open.</p>
                <noscript>
                  To join, email{' '}
                  <a className={link} href="mailto:hello@rustanything.ai?subject=Seller%20waitlist">
                    hello@rustanything.ai
                  </a>
                  .
                </noscript>
                <WaitlistForm
                  list="seller"
                  noteLabel="What do your skills do?"
                  notePlaceholder="Code review for Go, Terraform audits…"
                  button="Join the seller waitlist"
                  done="You’re on the seller waitlist. We’ll email you when submissions open."
                  secondary
                />
              </details>
            </div>
          </div>
        </main>
      </div>
      <Footer locale={LOCALE} />
    </div>
  )
}
