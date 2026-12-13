---
title: Tezkor boshlash
description: python-anything'ni o'rnating, uni kodlash agentingizda ro'yxatdan o'tkazing va siklni birinchi birlikda ishga tushiring.
---

# Tezkor boshlash

## O'rnatishni agentingizga topshiring

Buni Claude Code, Codex, Cursor yoki Gemini CLI'ga joylashtiring:

```text
Install python-anything: run `cargo install python-anything`, then `python-anything setup`.
Tell me when to restart you.
```

## Yoki o'zingiz o'rnating

::: tabs
== cargo
```sh
cargo install python-anything   # crates.io'dan
python-anything setup           # uni Claude Code, Codex, Cursor va Gemini CLI'da ro'yxatdan o'tkazadi
```
== npm
```sh
npm install -g python-anything
python-anything setup
```
:::

Hali Rust toolchain'ingiz yo'qmi? macOS, Linux va Windows uchun tayyor binary fayllar har bir [GitHub release](https://github.com/erkamyaman/rust-anything/releases)'ga biriktirilgan, JavaScript loyihalari uchun esa npm xuddi shu binary'ni o'rnatadi.

`setup` topgan har bir agentiga MCP serverni qo'shadi va workflow skill'ini agent skill'larni o'qiydigan joyga o'rnatadi. U nimalarni o'zgartirishini [Agentingizni sozlash](/docs/introduction/agents) sahifasidan ko'ring.

## Agentingizdan so'rang

- *"Bu CLI'ni python-anything bilan boshidan oxirigacha Rust'da qayta yoz va u xuddi shunday ishlashini isbotla."*
- *"Bu qidiruv sekin tuyulyapti. python-anything bilan profilini ol va issiq siklni Rust'ga ko'chir."*
- *"`src/parser/` ni python-anything bilan Rust'ga ko'chirishni rejalashtir; birinchi birlikni port qil va isbotla."*
- *"`rust/text-rs` dagi Rust portini asl nusxaga qarshi benchmark qil va uni chiqarish kerakmi, ayt."*

## Yoki qadamlarni o'zingiz bajaring

x18n'ning `fuzzyScore` funksiyasidagi qadamlar: `profile` issiq siklni topadi, `bridge --batch` crate'ni generatsiya qiladi, `gate` o'tadi va benchmark uni TypeScript bilan solishtiradi.

```sh
python-anything profile . -- node bench.mjs              # nima issiq va uni kim chaqiradi
python-anything bridge . src/fuzzy.ts --batch fuzzyScore:text
# src/port.rs ni yozing (yoki agentingizga yozdiring), so'ng:
python-anything record rust/fuzzy-rs && python-anything build rust/fuzzy-rs
python-anything diff rust/fuzzy-rs                       # har bir yozib olingan holat mos kelishi kerak
python-anything bench rust/fuzzy-rs                      # tezroqmi? hukm aytadi
python-anything gate rust/fuzzy-rs                       # tayyor degani, bu o'tadi degani
```

Har bir qadam [Sikl](/docs/concepts/the-loop) sahifasida tushuntirilgan.

::: tip Biror narsa yetishmasa
Runtime, agent sozlamalari yoki MCP server yo'qligi yoki eskirganligi sababli biror qadam muvaffaqiyatsiz bo'lsa, [`python-anything doctor`](/docs/introduction/doctor) ni ishga tushiring.
:::
