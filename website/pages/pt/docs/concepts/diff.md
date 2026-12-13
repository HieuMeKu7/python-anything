---
title: Diff e diferenças conhecidas
description: O diff reproduz cada caso registado contra o Rust. O known-diffs.jsonl regista as diferenças intencionais, e registos desatualizados fazem falhar o gate.
---

# Diff e diferenças conhecidas

```sh
python-anything build <crate>
python-anything diff <crate>                     # tem de dar N/N
python-anything diff <crate> --json
```

O `diff` reproduz o `cases.jsonl` contra o módulo Rust compilado, chamado da mesma forma que os chamadores do original o chamam, e lista as divergências. Uma divergência é uma diferença de comportamento: corrija a migração, nunca o registo.

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

A linha `comparison:` vem primeiro e diz com que rigor os resultados foram comparados. Cada diferença distinta agrupa os casos que falham e diferem primeiro no mesmo sítio, com quantos casos abrange e um id curto, por isso uma correção resolve muitas vezes muitos casos; a linha `at` por baixo de uma divergência diz onde, no resultado, ela difere primeiro.

## Diferenças conhecidas

Por vezes a migração deve mesmo diferir: o utilizador quer que corrija um bug do original. Pergunte primeiro e depois adicione uma linha por caso a `<crate>/known-diffs.jsonl`:

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

Copie `fn`, `args` e `actual` do `diff --json`. Esse caso passa então apenas com exatamente esse resultado, e o `gate` falha assim que deixar de diferir, por isso remova a linha nessa altura.

## Registos desatualizados

O `record` guarda uma impressão digital dos ficheiros da unidade original em `recorded-from.json`. Quando o original muda mais tarde, o `diff` assinala o registo desatualizado e termina com o código 1 (mesmo quando todos os casos coincidem), e o `gate` falha até registar de novo, em vez de passar contra o que o original costumava fazer. Se o `gate` disser que o registo está desatualizado, registe de novo antes de continuar a migrar.

## Quando a migração estagna

O `diff` acompanha o progresso entre compilações. Quando indica que a migração estagnou (o seu `trend.stalled`: três alterações seguidas ao `port.rs` não fizeram corresponder nenhum caso novo), pare de editar. As divergências restantes podem precisar de uma regra que só o utilizador conhece, ou essas funções podem ficar no original por agora.

## Tolerância de floats

Se a crate foi registada com `--float-tolerance`, o `diff` utiliza-a; `--float-tolerance` no `diff` substitui-a numa execução. Consulte [Tolerância de floats](/docs/concepts/float-tolerance).
