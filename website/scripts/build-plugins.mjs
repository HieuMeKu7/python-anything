import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { createRequire } from 'node:module'
import satori from 'satori'
import { Resvg, initWasm } from '@resvg/resvg-wasm'
import { REPO_ROOT, WEBSITE_ROOT, expandIncludes } from './md-include.mjs'
import { docPages, PAGES_DIR } from './pages.mjs'

const require = createRequire(import.meta.url)
const LOGO_FILE = join(REPO_ROOT, 'docs', 'assets', 'icon.svg')
const OG_LOGO = join(REPO_ROOT, 'website', 'public', 'icon-192.png')
const OG_CRAB = join(REPO_ROOT, 'docs', 'assets', 'logo.png')
function isClientDir(ctx, options) {
  if (!options.dir) return false
  const env = ctx.environment?.name
  return env ? env === 'client' : basename(options.dir) === 'client'
}

export function faviconPlugin() {
  const serve = (server) => {
    server.middlewares.use((req, res, next) => {
      if (req.url?.split('?')[0] !== '/favicon.svg') return next()
      res.setHeader('Content-Type', 'image/svg+xml')
      res.end(readFileSync(LOGO_FILE))
    })
  }
  return {
    name: 'python-anything-favicon',
    configureServer: serve,
    configurePreviewServer: serve,
    writeBundle(options) {
      if (!isClientDir(this, options)) return
      writeFileSync(join(options.dir, 'favicon.svg'), readFileSync(LOGO_FILE))
    },
  }
}

const LOCALE_CODES = ['en', 'tr', 'zh', 'zh-tw', 'de', 'fr', 'ru', 'uk', 'ja', 'ko', 'az', 'uz', 'kk', 'ky', 'tk', 'tt', 'pt', 'ar', 'fa', 'vi', 'hi', 'es', 'it', 'id', 'ta']

function searchEntries(locale = 'en') {
  const prefix = locale === 'en' ? '/docs/' : `/${locale}/docs/`
  return docPages(locale)
    .filter((p) => p.route.startsWith(prefix))
    .map(({ route, title, description, headings, body }) => ({
      href: route,
      title,
      description,
      headings: headings.map(({ text, slug }) => ({ text, slug })),
      body,
    }))
}

export function searchIndexPlugin() {
  return {
    name: 'python-anything-search-index',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const m = /^\/search-index\.([a-z-]+)\.json$/.exec(req.url?.split('?')[0] ?? '')
        if (!m || !LOCALE_CODES.includes(m[1])) return next()
        res.setHeader('Content-Type', 'application/json')
        res.end(JSON.stringify(searchEntries(m[1])))
      })
    },
    writeBundle(options) {
      if (!isClientDir(this, options)) return
      let total = 0
      for (const loc of LOCALE_CODES) {
        const entries = searchEntries(loc)
        total += entries.length
        writeFileSync(join(options.dir, `search-index.${loc}.json`), JSON.stringify(entries))
      }
      console.log(`search-index: ${total} pages`)
    },
  }
}

let wasmReady
function fonts() {
  const file = (family, w) =>
    readFileSync(require.resolve(`@fontsource/${family}/files/${family}-latin-${w}-normal.woff`))
  return [
    { name: 'Plex', data: file('ibm-plex-sans', 500), weight: 500, style: 'normal' },
    { name: 'PlexCond', data: file('ibm-plex-sans-condensed', 600), weight: 600, style: 'normal' },
  ]
}

function h(type, style, ...kids) {
  const children = kids.filter((c) => c != null)
  const props = { style: { display: 'flex', ...style } }
  if (type === 'img') return { type, props: { ...style, style: { display: 'flex' } } }
  return { type, props: { ...props, children: children.length === 1 ? children[0] : children } }
}

export async function renderOg({ title, eyebrow, home = false }) {
  wasmReady ??= initWasm(readFileSync(require.resolve('@resvg/resvg-wasm/index_bg.wasm')))
  await wasmReady
  const png = (file) => `data:image/png;base64,${readFileSync(file).toString('base64')}`
  const page = {
    width: 1200,
    height: 630,
    flexDirection: 'column',
    justifyContent: 'space-between',
    backgroundColor: '#fafafa',
    color: '#111111',
    fontFamily: 'Plex',
    position: 'relative',
  }
  const bar = h('div', { position: 'absolute', left: 0, right: 0, bottom: 0, height: 12, backgroundColor: '#b34a1a' })
  const brand = h(
    'div',
    { alignItems: 'center', gap: '20px' },
    h('img', { src: png(OG_LOGO), width: 72, height: 72 }),
    h('div', { fontSize: 34, fontWeight: 600, fontFamily: 'PlexCond' }, h('span', { color: '#b34a1a' }, 'Rust'), '\u00a0Anything'),
  )
  const url = h(
    'div',
    { alignSelf: 'flex-start', fontSize: 26, fontWeight: 500, backgroundColor: '#ffffff', border: '2px solid #111111', borderRadius: '12px', padding: '8px 16px' },
    'rustanything.ai',
  )
  const tree = home
    ? h(
        'div',
        { ...page, width: 1120, flexDirection: 'row', alignItems: 'center', justifyContent: 'flex-start', padding: '0 0 0 80px' },
        h(
          'div',
          { flexDirection: 'column', gap: '34px', width: 740 },
          brand,
          h(
            'div',
            { flexDirection: 'column', fontFamily: 'PlexCond', fontSize: 66, fontWeight: 600, lineHeight: 1.05, letterSpacing: '-0.01em' },
            h('div', {}, 'Rewrite your app in Rust.'),
            h('div', { color: '#b34a1a' }, 'Prove it behaves the same.'),
          ),
          url,
        ),
        h('img', { src: png(OG_CRAB), width: 360, height: 360 }),
        bar,
      )
    : h(
        'div',
        { ...page, width: 1040, height: 506, padding: '60px 80px 64px' },
        brand,
        h(
          'div',
          { flexDirection: 'column', gap: '18px' },
          eyebrow ? h('div', { fontSize: 30, fontWeight: 500, color: '#555555' }, eyebrow) : null,
          h('div', { width: 1040, fontFamily: 'PlexCond', fontSize: title.length > 30 ? 70 : 88, fontWeight: 600, lineHeight: 1.05, letterSpacing: '-0.01em' }, title),
        ),
        url,
        bar,
      )
  const svg = await satori(tree, { width: 1200, height: 630, fonts: fonts() })
  return new Resvg(svg).render().asPng()
}

export function ogImagePlugin(groupOf) {
  return {
    name: 'python-anything-og-images',
    apply: 'build',
    async writeBundle(options) {
      if (!isClientDir(this, options)) return
      const pages = [{ route: '/', title: 'Rewrite your whole app in Rust', eyebrow: '', home: true }]
      for (const p of docPages()) {
        if (p.route.startsWith('/docs/')) pages.push({ route: p.route, title: p.title, eyebrow: groupOf(p.route) })
      }
      for (const p of pages) {
        const out = join(options.dir, 'og', p.route === '/' ? 'index.png' : `${p.route.slice(1)}.png`)
        mkdirSync(dirname(out), { recursive: true })
        writeFileSync(out, await renderOg(p))
      }
      console.log(`og-images: ${pages.length} images`)
    },
  }
}

export function notFoundPlugin() {
  return {
    name: 'python-anything-404',
    apply: 'build',
    writeBundle(options) {
      if (!isClientDir(this, options)) return
      writeFileSync(
        join(options.dir, '404.html'),
        readFileSync(join(WEBSITE_ROOT, 'content', '404.html'), 'utf8'),
      )
    },
  }
}

const SITE = 'https://rustanything.ai'

export function llmsFull(order = []) {
  const rank = new Map(order.map((path, i) => [path, i]))
  const pages = docPages('en')
    .filter((p) => p.route.startsWith('/docs/'))
    .sort((a, b) => (rank.get(a.route) ?? 1e9) - (rank.get(b.route) ?? 1e9) || a.route.localeCompare(b.route))
  const parts = pages.map((p) => {
    const src = readFileSync(join(PAGES_DIR, 'en', `${p.route.slice(1)}.md`), 'utf8')
    const body = expandIncludes(src.replace(/^---\n[\s\S]*?\n---\n?/, ''))
      .replace(/<!--[\s\S]*?-->/g, '')
      .replace(/\]\(\//g, `](${SITE}/`)
      .replace(/(href|src)="\//g, `$1="${SITE}/`)
      .replace(/\n{3,}/g, '\n\n')
      .trim()
    return `<!-- ${SITE}${p.route} -->\n\n${body}`
  })
  return `# Python Anything: full documentation\n\n> Every page of ${SITE}/docs in one file. The short index is ${SITE}/llms.txt.\n\n${parts.join('\n\n---\n\n')}\n`
}

export function llmsFullPlugin(order) {
  return {
    name: 'python-anything-llms-full',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (req.url?.split('?')[0] !== '/llms-full.txt') return next()
        res.setHeader('Content-Type', 'text/plain; charset=utf-8')
        res.end(llmsFull(order))
      })
    },
    writeBundle(options) {
      if (!isClientDir(this, options)) return
      const text = llmsFull(order)
      writeFileSync(join(options.dir, 'llms-full.txt'), text)
      console.log(`llms-full: ${text.length} chars`)
    },
  }
}
