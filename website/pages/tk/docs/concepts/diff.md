---
title: Diff we belli tapawutlar
description: diff ýazga alnan her ýagdaýy Rust-a garşy gaýtadan işledýär. known-diffs.jsonl bilkastlaýyn tapawutlary ýazga alýar, köne ýazgylar bolsa gate-den geçmeýär.
---

# Diff we belli tapawutlar

```sh
python-anything build <crate>
python-anything diff <crate>                     # N/N bolmaly
python-anything diff <crate> --json
```

`diff` `cases.jsonl` faýlyny gurlan Rust moduluna garşy, asyl nusganyň çagyryjylary nähili çagyrýan bolsa, şeýle gaýtadan işledýär we gabat gelmezlikleri sanaýar. Gabat gelmezlik özüni alyp barşdaky tapawutdyr: porty düzediň, hiç haçan ýazgyny däl.

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

`comparison:` setiri birinji gelýär we netijeleriň näderejede berk deňeşdirilendigini aýdýar. Her distinct difference ilki bir ýerde tapawutlanýan şowsuz ýagdaýlary toparlaýar, näçe ýagdaýy öz içine alýandygyny we gysga id-ni görkezýär, şonuň üçin bir düzediş köplenç köp ýagdaýy düzedýär; gabat gelmezligiň aşagyndaky `at` setiri netijäniň nirede ilki tapawutlanýandygyny aýdýar.

## Belli tapawutlar

Käwagt port bilkastlaýyn tapawutlanmaly: ulanyjy onuň asyl nusganyň ýalňyşlygyny düzetmegini isleýär. Ilki soraň, soňra `<crate>/known-diffs.jsonl` faýlyna her ýagdaý üçin bir setir goşuň:

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

`fn`, `args` we `actual` bahalaryny `diff --json`-dan göçüriň. Şondan soň şol ýagdaý diňe edil şol netije bilen geçýär, tapawut ýok bolanda bolsa `gate` şowsuz bolýar, şonda setiri aýyryň.

## Köne ýazgylar

`record` asyl birligiň faýllarynyň barmak yzyny `recorded-from.json` içinde saklaýar. Asyl nusga soňra üýtgände, asyl nusganyň öň eden zadyna garşy geçmegiň ýerine, siz täzeden ýazga alýançaňyz `diff` könelen ýazgy barada habar berýär we 1 kody bilen tamamlanýar (ähli ýagdaýlar gabat gelse-de), we `gate` şowsuz bolýar. Eger `gate` ýazgynyň könedigini aýtsa, geçirmegi dowam etmezden öň täzeden ýazga alyň.

## Port duranda

`diff` gurluşlaryň arasynda ösüşi yzarlaýar. Ol portuň durandygyny aýdanda (onuň `trend.stalled`-y: `port.rs`-e yzygiderli üç üýtgeşme hiç bir gabat gelýän ýagdaý goşmady), üýtgetmegi bes ediň. Galan gabat gelmezlikler diňe ulanyjynyň bilýän düzgünini talap edip biler ýa-da şol funksiýalar häzirlikçe asyl nusgada galyp biler.

## Float rugsady

Eger crate `--float-tolerance` bilen ýazga alnan bolsa, `diff` ony ulanýar; `diff`-däki `--float-tolerance` ony bir işletme üçin üýtgedýär. [Float rugsady](/docs/concepts/float-tolerance) sahypasyna serediň.
