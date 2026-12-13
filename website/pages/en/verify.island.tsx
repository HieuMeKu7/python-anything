import Navbar from '../../components/site/Navbar' with { island: 'load' }
import Footer from '../../components/site/Footer'
import { Head } from '../../components/landing/Home'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'
import { REPO_URL } from '../../lib/site'

const LOCALE = 'en'
const RW = `${REPO_URL}/blob/main/docs/real-world.md`

const PORTS = [
  {
    name: 'ESLint',
    what: 'The CLI with 90 rules, in front of ESLint 10.15.0',
    big: '10,585/10,585',
    result: 'CLI runs byte-identical (stdout, stderr, exit code) at 3.6% fallback; 10,204 answered fully in Rust',
    recorded: '8,856 runs from ESLint’s own rule tests, 902 on real files, 555 linter-core runs and 272 traps, each run twice',
    matched:
      'espree types a keyword used as a property name (a.if) as Identifier, except let, static and yield, which stay Keyword',
    href: `${RW}#eslint`,
  },
  {
    name: 'Prettier',
    what: 'JS, TS, JSON, GraphQL, YAML, Markdown, CSS, SCSS and Less',
    big: '17,224/17,224',
    result:
      'CLI cases byte-identical at 7.9% fallback; 15,861 formatted fully in Rust. About 6M fuzzing runs then found about 75 more differences, now fixed or handed to Prettier',
    recorded:
      'Prettier’s own format fixtures, the same fixtures with common options, real files from three repositories, config files and traps',
    matched:
      'Prettier’s docs share subtrees, and propagateBreaks marks a shared group once for all its uses; the Rust doc keeps that identity',
    href: `${RW}#prettier`,
  },
  {
    name: 'json-server',
    what: 'A whole Node server, lifted to a pure Rust binary',
    big: '514/514',
    result: 'HTTP requests matched by a 5.3 MB Rust binary at 0% fallback; six units pass gate',
    recorded: 'Every route and method, 29 malformed JSON bodies, /__proto__, bad escapes and 245 traps, each recorded twice',
    matched:
      'HEAD /posts runs the GET handler, then POST’s, and answers POST’s 400: tinyhttp matches every route again after each next()',
    href: '/docs/real-world/json-server',
  },
  {
    name: 'ffmpeg libavutil',
    what: '10 crates: adler32, base64, mathematics, avstring, rational, parseutils, CRC, MD5, SHA and murmur3',
    big: '225,980/226,447',
    result: 'Calls compared and matched. The driver counted 467 skips for undefined C behavior as passes. All 10 crates passed gate.',
    recorded:
      'ffmpeg’s own test vectors and FATE references, plus integer limits, buffers one byte too small, and every hash input fed at ten chunk sizes',
    matched:
      'A bug in ffmpeg itself: av_murmur3 gives a different digest when a 16-byte block is split across two calls. The port keeps it, since the bar is identical output',
    href: `${RW}#ffmpeg`,
  },
  {
    name: 'Fuse.js',
    what: 'Fuzzy search over string lists',
    big: '3,414/3,414',
    result: 'Cases matched on the first build; the drop-in returns byte-identical results to Fuse on 360 searches',
    recorded:
      'Titles from Fuse’s own fixtures, non-ASCII, emoji, patterns longer than 32 units, every option, and 149 wrong-typed options',
    matched: 'Bitap runs on 32-bit JS integers: 1 << 31 is negative, and (1 << 31) - 1 becomes 2147483647 at the next shift',
    href: '/docs/real-world/fuse-js',
  },
  {
    name: 'vercel/ms',
    what: 'A tiny duration parser and formatter',
    big: '975/975',
    result: 'Cases matched',
    recorded: 'Generated cases, traps, and 340 calls captured from its 167 Jest tests',
    matched:
      'A /…/i regex without the u flag folds only ASCII, so with Rust’s regex "1 ſ" (long s) would have parsed as seconds',
    href: '/docs/real-world/vercel-ms',
  },
  {
    name: 'x18n',
    what: 'The case study: fuzzyScore and the rest of packages/core',
    big: '2,000/2,000',
    result: 'fuzzyScore cases after the fix (the first port matched 198/200); every gate across packages/core passes',
    recorded: '2,000 cases for fuzzyScore; 9,582 across packages/core',
    matched: 'JS indexOf counts UTF-16 code units, so an emoji is two positions; the first port counted Rust chars',
    href: '/docs/real-world/x18n',
  },
] as const

const CHECKS = [
  ['Recorded behavior', 'Replay compares results under the selected rules. Look for accepted differences, known failures, tolerances and skipped cases.'],
  ['New inputs', 'When enabled for supported TypeScript, JavaScript and Python bindings, held-out checks try new inputs and variations of recorded cases.'],
  ['Hard-coded answers', 'The literals check looks for suspicious copies of recorded values in Rust.'],
  ['Calling the original', 'Runtime and process checks scan the port for calls into the original, subprocesses or reads from recordings. Check application fallback separately.'],
  ['Build and error paths', 'Gate checks the build, tests and API where applicable. It also checks for stubs and panic paths in functions expected to return errors.'],
  ['Recordings and tests', 'Gate checks recording integrity and compares test and assertion counts against a saved baseline. Counts alone cannot establish that the same behavior is tested.'],
] as const

export default function Verify() {
  const m = messages(LOCALE)
  return (
    <div className="bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/verify" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <main id="main-content" className="home verify" tabIndex={-1}>
        <section className="hero verify-hero">
          <div className="wrap">
            <h1>How each port is checked</h1>
            <p className="sub">
              A match means the observed outputs agree for the cases checked under the chosen rules.
              A passing gate means the configured checks passed. Review exceptions and skips before rollout.
              The free CLI runs these checks without Pro.
            </p>
          </div>
        </section>

        <section className="section" aria-labelledby="tests">
          <div className="wrap">
            <Head
              id="tests"
              title="What can a passing test miss?"
              desc="A suite checks the cases someone thought to write down. An agent can satisfy it in ways that change everything else: a different rounding, a string counted in characters instead of UTF-16 units, an error with another message. The tests stay green."
              locale={LOCALE}
            />
            <div className="panel verify-why">
              <div className="titlebar">what record runs the original on</div>
              <ul>
                <li>Generated edge cases for every parameter</li>
                <li>
                  Traps: UTF-16, <code>-0</code>, <code>NaN</code>, 32-bit overflow, prototype names
                </li>
                <li>Your real inputs</li>
                <li>
                  With <code>--from-tests</code>, every call the project’s own tests make
                </li>
              </ul>
              <p>Whatever the original returned or threw is the answer the Rust has to give.</p>
            </div>
          </div>
        </section>

        <section className="section" aria-labelledby="ports">
          <div className="wrap">
            <Head
              id="ports"
              title="Port by port"
              desc="A port can return the right answer by handing a case back to the original. The fallback rate shows how often this happened. Check it separately from the match count before retiring the original."
              locale={LOCALE}
            />
            <div className="ports verify-ports">
              {PORTS.map((p) => (
                <a key={p.name} href={p.href} className="port-card">
                  <div className="port-top">
                    <span className="port-kind">{p.name}</span>
                    <span className="badge">{m.home.verified}</span>
                  </div>
                  <div className="big">{p.big}</div>
                  <p>{p.result}</p>
                  <dl className="verify-facts">
                    <dt>Recorded</dt>
                    <dd>{p.recorded}</dd>
                    <dt>Had to match</dt>
                    <dd>{p.matched}</dd>
                  </dl>
                  <span className="verify-what">{p.what}</span>
                </a>
              ))}
            </div>
          </div>
        </section>

        <section className="section" aria-labelledby="gate">
          <div className="wrap">
            <Head
              id="gate"
              title="What gate checks"
              desc="Check the report for warnings, disabled checks and approved exceptions. The [gate reference](/docs/concepts/gate) explains when each check runs."
              locale={LOCALE}
            />
            <div className="panel vs-panel">
              <table className="vs verify-gate">
                <thead>
                  <tr>
                    <th scope="col">Area</th>
                    <th scope="col">What to review</th>
                  </tr>
                </thead>
                <tbody>
                  {CHECKS.map(([a, b]) => (
                    <tr key={a}>
                      <th scope="row">{a}</th>
                      <td data-label="What to review">{b}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>

        <section className="section" aria-labelledby="rerun">
          <div className="wrap">
            <Head
              id="rerun"
              title="Run it again yourself"
              desc={`Every port keeps its crate, its inputs and, where the license allows, its recorded cases in [demo/real-world](${REPO_URL}/tree/main/demo/real-world). Put the original in place as its README says, then run the three checks.`}
              locale={LOCALE}
            />
            <div className="panel">
              <div className="titlebar">~/demo/real-world</div>
              <pre>
                <code>
                  <span className="p">$ </span>
                  {'python-anything record <crate> --inputs <crate>/inputs.jsonl\n'}
                  <span className="p">$ </span>
                  {'python-anything diff <crate>\n'}
                  <span className="p">$ </span>
                  {'python-anything gate <crate>\n\n'}
                  <span className="c">{'# check the checker: plants wrong ports and a tampered recording\n'}</span>
                  <span className="c">{'# against a small built-in original; diff or gate must refuse each one\n'}</span>
                  <span className="p">$ </span>
                  {'python-anything selftest'}
                </code>
              </pre>
            </div>
          </div>
        </section>

        <section className="section last" aria-labelledby="limits">
          <div className="wrap">
            <Head
              id="limits"
              title="What it can’t catch"
              desc="Untested inputs may still behave differently. Behavior that depends on time, randomness, the machine or the network has to be pinned or left to the original. [What it can’t catch](/docs/concepts/limits) lists the gaps, and each write-up says what its port leaves to the original."
              locale={LOCALE}
            />
          </div>
        </section>
      </main>
      <Footer locale={LOCALE} />
    </div>
  )
}
