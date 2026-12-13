---
title: Çalt başlangyç
description: python-anything-i gurnaň, ony kodlaýyş agentiňiz bilen hasaba alyň we aýlawy ilkinji birlikde işlediň.
---

# Çalt başlangyç

## Gurnamagy agentiňize tabşyryň

Muny Claude Code, Codex, Cursor ýa-da Gemini CLI içine goýuň:

```text
Install python-anything: run `cargo install python-anything`, then `python-anything setup`.
Tell me when to restart you.
```

## Ýa-da özüňiz gurnaň

::: tabs
== cargo
```sh
cargo install python-anything   # crates.io-dan
python-anything setup           # ony Claude Code, Codex, Cursor we Gemini CLI bilen hasaba alýar
```
== npm
```sh
npm install -g python-anything
python-anything setup
```
:::

Entek Rust toolchain ýokmy? macOS, Linux we Windows üçin taýýar binar faýllar her [GitHub release](https://github.com/erkamyaman/rust-anything/releases) sahypasyna goşulan, JavaScript taslamalary üçin bolsa npm şol bir binar faýly gurnaýar.

`setup` tapan her agentine MCP serweri goşýar we workflow skill-ini agentiň skill-leri okaýan ýerine gurnaýar. Onuň nämeleri üýtgedýändigi üçin [Agentiňizi sazlaň](/docs/introduction/agents) sahypasyna serediň.

## Agentiňizden soraň

- *"Bu CLI-ni python-anything bilen başdan-aýak Rust-da täzeden ýaz we onuň edil şonuň ýaly işleýändigini subut et."*
- *"Bu gözleg haýal ýaly. Ony python-anything bilen profille we hot loop-y Rust-a göçür."*
- *"python-anything bilen `src/parser/` bukjasyny Rust-a geçirmegiň meýilnamasyny düz; birinji birligi geçir we subut et."*
- *"`rust/text-rs` içindäki Rust portuny asyl nusga bilen benchmark arkaly deňeşdir we ony çykarmalymy, aýt."*

## Ýa-da ädimleri özüňiz ýerine ýetiriň

x18n-iň `fuzzyScore` funksiýasyndaky ädimler: `profile` hot loop-y tapýar, `bridge --batch` crate-i döredýär, `gate` geçýär, benchmark bolsa ony TypeScript bilen deňeşdirýär.

```sh
python-anything profile . -- node bench.mjs              # näme gyzgyn we ony kim çagyrýar
python-anything bridge . src/fuzzy.ts --batch fuzzyScore:text
# src/port.rs ýazyň (ýa-da agentiňize tabşyryň), soňra:
python-anything record rust/fuzzy-rs && python-anything build rust/fuzzy-rs
python-anything diff rust/fuzzy-rs                       # ýazga alnan her ýagdaý gabat gelmeli
python-anything bench rust/fuzzy-rs                      # has çaltmy? netije aýdýar
python-anything gate rust/fuzzy-rs                       # taýýar diýmek şu geçýär diýmek
```

Her ädim [Aýlaw](/docs/concepts/the-loop) sahypasynda düşündirilýär.

::: tip Bir zat ýetmezçilik edende
Runtime, agent sazlamasy ýa-da MCP serwer ýok ýa-da köne bolany sebäpli bir ädim şowsuz bolsa, [`python-anything doctor`](/docs/introduction/doctor) işlediň.
:::
