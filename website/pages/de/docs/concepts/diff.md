---
title: Diff und bekannte Abweichungen
description: diff spielt jeden aufgezeichneten Fall gegen das Rust ab. known-diffs.jsonl hält beabsichtigte Abweichungen fest, und veraltete Aufzeichnungen lassen das Gate fehlschlagen.
---

# Diff und bekannte Abweichungen

```sh
python-anything build <crate>
python-anything diff <crate>                     # muss N/N sein
python-anything diff <crate> --json
```

`diff` spielt `cases.jsonl` gegen das gebaute Rust-Modul ab, aufgerufen so, wie die Aufrufer des Originals es aufrufen, und listet die Abweichungen. Eine Abweichung ist ein Verhaltensunterschied: Korrigiere die Portierung, nie die Aufzeichnung.

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

Die Zeile `comparison:` kommt zuerst und sagt, wie streng die Ergebnisse verglichen wurden. Jeder eindeutige Unterschied fasst die fehlschlagenden Fälle zusammen, die sich zuerst an derselben Stelle unterscheiden, mit der Zahl der Fälle und einer kurzen Id, sodass eine Korrektur oft viele Fälle behebt; die Zeile `at` unter einer Abweichung sagt, wo im Ergebnis sie zuerst abweicht.

## Bekannte Abweichungen

Manchmal soll die Portierung abweichen: Der Nutzer möchte, dass sie einen Fehler des Originals behebt. Frag zuerst und füge dann pro Fall eine Zeile zu `<crate>/known-diffs.jsonl` hinzu:

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

Kopiere `fn`, `args` und `actual` aus `diff --json`. Dieser Fall besteht dann nur mit genau diesem Ergebnis, und `gate` schlägt fehl, sobald er nicht mehr abweicht; entferne die Zeile dann.

## Veraltete Aufzeichnungen

`record` speichert einen Fingerabdruck der Dateien der ursprünglichen Unit in `recorded-from.json`. Ändert sich das Original später, meldet `diff` die veraltete Aufzeichnung und endet mit Exit-Code 1 (auch wenn jeder Fall passt), und `gate` schlägt fehl, bis du erneut aufzeichnest, statt gegen das zu bestehen, was das Original früher tat. Sagt `gate`, dass die Aufzeichnung veraltet ist, zeichne erneut auf, bevor du weiter portierst.

## Wenn die Portierung stockt

`diff` verfolgt den Fortschritt über Builds hinweg. Sagt es, dass die Portierung stockt (sein `trend.stalled`: drei Änderungen an `port.rs` hintereinander brachten keinen zusätzlichen übereinstimmenden Fall), hör auf zu editieren. Die verbleibenden Abweichungen brauchen vielleicht eine Regel, die nur der Nutzer kennt, oder diese Funktionen bleiben vorerst im Original.

## Float-Toleranz

Wurde das Crate mit `--float-tolerance` aufgezeichnet, nutzt `diff` sie; `--float-tolerance` bei `diff` überschreibt sie für einen Lauf. Siehe [Float-Toleranz](/docs/concepts/float-tolerance).
