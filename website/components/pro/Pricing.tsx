import { CHECKOUT_URL, LAUNCH, PRO, TEAM_SEAT, annualSaving } from '../../lib/pro'
import CopyButton from './CopyButton'

const secondary = 'block rounded-md border border-line px-3 py-3 text-center text-sm font-semibold hover:bg-brand-soft'
const plan = 'flex min-w-0 flex-col gap-4 p-5 sm:p-6'
const amount = 'font-display text-4xl font-semibold tracking-tight tabular-nums text-fg'
const details = 'space-y-2 text-sm leading-relaxed text-muted'

function Rate({ rate, team = false }: { rate: typeof PRO; team?: boolean }) {
  const unit = team ? ' per developer' : ''
  return (
    <div className="text-sm text-muted">
      <p className="group-has-[#yearly:checked]:hidden">
        <span className={amount}>${rate.monthly}</span>
        {unit} / month
      </p>
      <p className="hidden group-has-[#yearly:checked]:block">
        <span className={amount}>${rate.yearly}</span>
        {unit} / year
        <span className="mt-1 block text-good">
          Save ${annualSaving(rate)}
          {unit} vs. 12 standard monthly payments.
        </span>
      </p>
    </div>
  )
}

export default function Pricing() {
  return (
    <section aria-labelledby="pricing-title" className="group mt-14 border-t border-line pt-10">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h2 id="pricing-title" className="font-display text-3xl font-semibold tracking-tight">
            Compare plans
          </h2>
          <p className="mt-2 text-sm text-muted">Prices in USD. Paid plans renew until you cancel.</p>
        </div>
        <fieldset className="flex rounded-lg border border-line p-1 text-sm">
          <legend className="sr-only">Billing period</legend>
          {['Monthly', 'Yearly'].map((period) => (
            <label
              key={period}
              className="cursor-pointer rounded-md px-4 py-2 font-medium has-checked:bg-fg has-checked:text-bg has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-rust"
            >
              <input
                type="radio"
                name="billing"
                id={period.toLowerCase()}
                value={period.toLowerCase()}
                defaultChecked={period === 'Monthly'}
                className="sr-only"
              />
              {period}
            </label>
          ))}
        </fieldset>
      </div>
      <div className="mt-6 grid gap-px overflow-hidden rounded-xl border border-line bg-line lg:grid-cols-[1fr_1.2fr_1fr]">
        <div className={`${plan} bg-card`}>
          <h3 className="text-lg font-semibold">Free CLI</h3>
          <p className="text-sm text-muted">
            <span className={amount}>$0</span> / MIT license
          </p>
          <div className={details}>
            <p>Record the original, compare the Rust port and run the verification gate locally.</p>
            <p>Includes the local MCP server and workflow skill. No account required.</p>
          </div>
          <a className={`${secondary} mt-auto`} href="/docs/introduction/quick-start">
            Start with the CLI
          </a>
        </div>
        <div className={`${plan} bg-card shadow-[inset_0_3px_var(--rust)]`}>
          <h3 className="text-lg font-semibold text-rust">Pro</h3>
          <Rate rate={PRO} />
          <div className={details}>
            <p>One developer gets unlimited crate lookups, porting recipes and private skills through hosted MCP.</p>
            <p>Use Claude Code, Codex, Cursor or VS Code with a license key.</p>
          </div>
          <div className="mt-auto text-sm">
            <div className="mb-4 border-s-2 border-rust ps-3 group-has-[#yearly:checked]:hidden">
              <div className="flex flex-wrap items-center justify-between gap-1">
                <code className="font-semibold">{LAUNCH.code}</code>
                <CopyButton text={LAUNCH.code} label="Copy code" />
              </div>
              <p className="text-muted">
                For the first 100 monthly subscribers. If accepted, pay ${LAUNCH.monthly}/month while subscribed. Check
                the discount on Polar before paying.
              </p>
            </div>
            <p className="mb-4 hidden border-s-2 border-rust ps-3 group-has-[#yearly:checked]:block">
              Polar opens on monthly. Select <strong>Python Anything Pro (yearly)</strong> and confirm ${PRO.yearly} per
              year before paying.
            </p>
            <a
              href={CHECKOUT_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="block rounded-md bg-rust px-3 py-3 text-center font-semibold text-white hover:underline dark:text-[#160a04]"
            >
              Continue to Polar <span aria-hidden="true">↗</span>
              <span className="sr-only"> (opens in a new tab)</span>
            </a>
          </div>
        </div>
        <div className={`${plan} bg-card`}>
          <h3 className="text-lg font-semibold">Team</h3>
          <Rate rate={TEAM_SEAT} team />
          <div className={details}>
            <p>Pro for each developer, with one invoice, seat changes and priority email support.</p>
            <p>Email us with your team size. We offer custom plans above 25 developers.</p>
          </div>
          <a
            href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Pro%20for%20teams"
            className={`${secondary} mt-auto`}
          >
            Email about Team
          </a>
        </div>
      </div>
      <p className="mt-5 text-sm text-muted">
        Maintain an open-source project? You may qualify for 12 months of Pro at no cost.{' '}
        <a href="#maintainers" className="text-fg underline underline-offset-4 hover:text-rust">
          Check eligibility
        </a>
      </p>
    </section>
  )
}
