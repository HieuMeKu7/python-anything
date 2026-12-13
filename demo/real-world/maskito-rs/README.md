# maskito-rs

[Maskito](https://github.com/taiga-family/maskito) (Apache-2.0, `@maskito/core` and `@maskito/kit`
at commit `5bb93e4`) ported to Rust with python-anything, bridged with napi-rs. The case study is in
[`docs/real-world.md`](../../../docs/real-world.md#maskito).

Maskito formats what people type into text fields: numbers with separators, dates, times, date
ranges, date-times and fixed patterns. Its options are objects full of closures and `RegExp`s, which
no bridge carries, so `adapter/maskito.ts` describes a mask as data (`{kind: 'number', params}`, or
a pattern of fixed characters and regex sources), builds the options with Maskito's own generators
and calls Maskito's own `maskitoTransform` and the kit's parse and stringify helpers. The crate
ports that file and everything it reaches in `projects/core` and `projects/kit`.

| Path | What it is |
| --- | --- |
| `src/port.rs`, `src/port/` | the port: `maskitoTransform`, the date, date range, date-time, number, time and pattern masks with their pre- and postprocessors, and the parse and stringify helpers |
| `src/port/jsre/` | a JS regular expression engine written for this port (Maskito builds regexes from user params, so the port needs V8's semantics, not Rust's); vendored as a module because `gate` refuses path dependencies |
| `src/port/tz.rs`, `src/port/tzdata.rs` | the local time zone as V8 sees it through ICU: ICU's way of finding the host's zone, the parts of its `OlsonTimeZone` and `SimpleTimeZone` that V8 calls, and ICU 78.3's zone data (tz 2026e), written by `scripts/tzdata.py` |
| `src/lib.rs`, `src/js.rs`, `src/wire.rs`, `index.cjs` | the bindings `python-anything bridge` generated, with the `TransformBatch` class (`--batch transform:value`) |
| `adapter/maskito.ts` | the unit that was bridged, recorded and ported; copied to `projects/rust-adapter/src/` of the checkout |
| `adapter/curated-inputs.mjs` | prints the `--inputs` lines: the masks Maskito's documentation shows, with the values people type into them and every caret and selection a field can have |
| `cases.jsonl.gz`, `recorded-from.json` | the 16,256 recorded cases and what they were recorded from |
| `scripts/prepare.sh` | builds the tree the crate was recorded and checked in, and writes `curated-inputs.jsonl` |
| `bench/bench.mjs` | Maskito against the port, per call and in batches; every row first checks both give the same results |
| `examples/prof.rs` | times the port's functions without the JS crossing |
| `scripts/tz-oracle.js` | V8's offsets and local times for every zone ID ICU knows and for `TZ` values ICU reads another way, for the port's `zone_oracle` test |
| `scripts/zone-edges.mjs` | `--inputs` lines at every change of offset since 1900 of the zone it runs in, for recording in that zone |
| `scripts/zone-switch.mjs` | Maskito against the port after the program assigns `process.env.TZ` |

## Rerun

Needs Node 24.16 or later on PATH (Maskito's `engines`; its `npm ci` refuses older ones), python-anything
and a Rust toolchain.

```sh
scripts/prepare.sh /tmp/maskito          # clone at 5bb93e4, npm ci, adapter, bundle, this crate
cd /tmp/maskito
export TZ=UTC                            # the zone the cases were recorded in
python-anything build rust/maskito-rs
python-anything diff rust/maskito-rs
python-anything gate rust/maskito-rs
node rust/maskito-rs/bench/bench.mjs .
```

To record again, from the same folder (about 5 seconds; `record` reads Maskito's TypeScript
through the tsconfig `paths` of the checkout):

```sh
python-anything record rust/maskito-rs --messages --inputs rust/maskito-rs/curated-inputs.jsonl
```

The fingerprint in `recorded-from.json` covers the adapter and the 175 files of `projects/core`
and `projects/kit` it imports. `bench/bench.mjs` times the original as an app ships it: the adapter
bundled by esbuild (`projects/rust-adapter/dist/maskito.mjs`, made by `prepare.sh`).

## Time zones

Maskito reads and writes dates in local time, which V8 asks of ICU, and the port follows the local
time zone the same way (`src/port/tz.rs`): it finds the host's zone as ICU does (`TZ`, then the
file `/etc/localtime` links to, then a file of `/usr/share/zoneinfo` with the same bytes, then the
C library's zone names), carries ICU's zone data and answers what ICU's zones answer. Maskito's
default min and max dates and its `Intl.DateTimeFormat` keep the zone the module loaded in, so the
port takes that zone when its library loads. The recorded cases hold Maskito's answers in UTC, so
`diff` and `gate` replay them with `TZ=UTC`. To check another zone, record and replay in it, with
inputs at each of its changes of offset since 1900 (in a copy of the checkout: `record` replaces
`cases.jsonl`), and compare the two after the program changes its zone:

```sh
export TZ=America/Sao_Paulo
node rust/maskito-rs/scripts/zone-edges.mjs > edges.jsonl
cat rust/maskito-rs/curated-inputs.jsonl edges.jsonl > inputs.jsonl
python-anything record rust/maskito-rs --messages --inputs inputs.jsonl
python-anything diff rust/maskito-rs
node rust/maskito-rs/scripts/zone-switch.mjs .
```

V8's own answers, for every zone ID ICU knows and for `TZ` values ICU reads another way, against
the port's: `zoneinfo64.txt` is `tzdata/icunew/2026e/44/zoneinfo64.txt` of
<https://github.com/unicode-org/icu-data>, the data of Node 24.22.3's ICU, which `tzdata.py` also
turns into `src/port/tzdata.rs`.

```sh
python3 rust/maskito-rs/scripts/tzdata.py zoneinfo64.txt --json > icu.json
node rust/maskito-rs/scripts/tz-oracle.js icu.json > oracle.jsonl
MASKITO_TZ_ORACLE=$PWD/oracle.jsonl cargo test --release --manifest-path rust/maskito-rs/Cargo.toml zone_oracle -- --ignored --test-threads=1
```

On Linux x86_64 with Node 24.22.3 (2026-12-07): the oracle's 652 `TZ` values, 1,193,600 probes, 0
differences, and the same for 13 setups of `/etc/localtime` (a link, a relative link, a link to
`posixrules`, a link outside `zoneinfo`, two copies, none, and six files no zone matches, which ICU
reads through the C library's zone names); the crate recorded and replayed as above in 28 settings
of `TZ` (23 zone IDs from Kiritimati to Pago Pago, and `TZ` empty, unset, `PST`, `JST-9` and a POSIX
rule), 16,256 to 31,539 cases each, 617,128 of 617,157 the same and the other 29 Noronha's, where
V8's offset cache answered (Limits); `zone-switch.mjs` loaded in three zones and unset, 56,480 calls
each, the same. Nine planted mistakes each fail `zone_oracle` (the instant ICU picks in a gap, the
sign of a rule's UTC time, a rule's wall time, the check of three- and four-letter IDs, the
look-ahead for local times, the colon before an ID, the `posix/` prefix, which IDs are valid, the
offset of the fixed zone ICU makes), and `zone-switch.mjs` fails on 32,026 of its calls when the
port takes the zone at its first call. Two planted mistakes pass: `>` for `>=` where the final rule
starts, at instants and at local times, where both paths give the same offset in every zone.

## Limits

- **Time zone.** The port answers what V8 answers with its offset cache empty. V8 caches offsets and
  assumes no two changes within 19 days, so for a while after it has looked up times near a shorter
  period (Noronha's week of summer time in October 2000) it can answer with the offset around it: 29
  of the 18,826 cases recorded in `America/Noronha` differ that way, and with the cache emptied
  before each `Date` operation Maskito gives the port's answers on all of them. The port carries the
  zone data of Node 24.22.3 (ICU 78.3, tz 2026e): under a Node whose ICU has other data, the two
  differ where the data does. It finds the zone as ICU does on Linux and macOS (only Linux was
  checked); on Windows it follows `TZ` when ICU knows the name and is UTC otherwise. Node looks for
  the zone again whenever `process.env.TZ` is assigned, the port when the value of `TZ` changes; the
  top of `src/port/tz.rs` says when the two differ.
- **Not ported.** `@maskito/phone` (libphonenumber-js), the DOM side (`Maskito` on an element, the
  plugins, the Angular, React and Vue bindings), and `locale` params, which come from V8's ICU
  data: the adapter refuses them, and so does the port.
- **Regexes.** The engine covers what Maskito builds: patterns without the `u` and `v` flags, flags
  from `gimsy`. The adapter refuses other flags. Against V8 it was checked on 657,180 generated
  cases with 0 differences ([`../maskito-rs-regex-oracle`](../maskito-rs-regex-oracle), whose
  library is `src/port/jsre/mod.rs`). Where it still differs, a user's pattern mask could notice:
  inside a modifier group (`(?i:...)`) the engine follows the specification where V8 13.6 does not
  (29 of 73,838 generated cases with one), the two run out of backtracking stack at different input
  lengths (millions of units), and V8 refuses to compile about 6,000 alternatives in a row where the
  engine runs them. The top of `src/port/jsre/mod.rs` lists each with examples.
- **Slower calls.** One call at a time, some calls are slower than Maskito (two runs, numbers in
  [`docs/real-world.md`](../../../docs/real-world.md#maskito)): `transform` with a phone pattern
  (0.52x and 0.53x; building the mask from its spec is most of a call, and a batch builds it once)
  and `parseDate` (0.74x and 0.72x), and on its recorded cases `parseDateTime` too. A `Date`
  crosses the bridge as its time value; following the time zone adds 0.09 to 0.38 µs to a call
  that makes or reads a date. `python-anything bench` advises switching on the seven functions that
  are at least 1.1x faster in both of its runs.
- **One such module per process.** The crate's `Cargo.toml` was generated before `bridge` asked for
  mimalloc's `local_dynamic_tls` feature, so a second module built the same way (another build of
  the port) does not load into the same Node process on glibc 2.39 ("cannot allocate memory in
  static TLS block"). `python-anything refresh` adds the feature, and mimalloc v2 for Apple targets,
  where v3 puts every copy's thread heap in the same two slots. Built with the feature, the port
  loaded next to another module in either order, and took 0.99x to 1.16x the time (1.045x at the
  median) on the batch and single-call rows, both builds timed in one process. The numbers above
  are for the crate as it is.
