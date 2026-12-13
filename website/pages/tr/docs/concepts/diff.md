---
title: Diff ve bilinen farklar
description: diff kaydedilen her vakayı Rust'a karşı yeniden oynatır. known-diffs.jsonl kasıtlı farkları kaydeder ve eskimiş kayıtlar gate'i başarısız kılar.
---

# Diff ve bilinen farklar

```sh
python-anything build <crate>
python-anything diff <crate>                     # N/N olmalı
python-anything diff <crate> --json
```

`diff`, `cases.jsonl`'i derlenmiş Rust modülüne karşı, orijinali çağıranların çağırdığı şekilde yeniden oynatır ve uyuşmazlıkları listeler. Bir uyuşmazlık bir davranış farkıdır: kaydı değil, portu düzeltin.

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

`comparison:` satırı önce gelir ve sonuçların ne kadar sıkı karşılaştırıldığını söyler. Her ayrı fark, ilk olarak aynı yerde ayrışan başarısız durumları gruplar, kaç durumu kapsadığını ve kısa bir id'yi gösterir; bu yüzden tek bir düzeltme çoğu zaman birçok durumu çözer. Bir uyuşmazlığın altındaki `at` satırı, sonucun ilk nerede ayrıştığını söyler.

## Bilinen farklar

Bazen portun farklı olması amaçlanır: kullanıcı, orijinaldeki bir hatayı düzeltmesini ister. Önce sorun, ardından her vaka için `<crate>/known-diffs.jsonl` dosyasına bir satır ekleyin:

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

`fn`, `args` ve `actual` değerlerini `diff --json`'dan kopyalayın. O vaka bundan sonra yalnızca tam olarak o sonuçla geçer ve artık farklı olmadığında `gate` başarısız olur; o zaman satırı kaldırın.

## Eskimiş kayıtlar

`record`, orijinal birimin dosyalarının bir parmak izini `recorded-from.json` içine kaydeder. Orijinal daha sonra değişirse, orijinalin eskiden yaptığına karşı geçmek yerine, siz yeniden kaydedene kadar `diff` eskimiş kaydı bildirip 1 koduyla çıkar (tüm durumlar eşleşse bile) ve `gate` başarısız olur. `gate` kaydın eskidiğini söylüyorsa, port etmeye devam etmeden önce yeniden kaydedin.

## Port tıkandığında

`diff`, derlemeler boyunca ilerlemeyi izler. Portun tıkandığını söylediğinde (`trend.stalled`: `port.rs`'e art arda yapılan üç değişiklik hiçbir yeni eşleşen vaka kazandırmadı), düzenlemeyi bırakın. Kalan uyuşmazlıklar yalnızca kullanıcının bildiği bir kural gerektirebilir ya da o fonksiyonlar şimdilik orijinalde kalabilir.

## Kayan nokta toleransı

Crate `--float-tolerance` ile kaydedildiyse `diff` onu kullanır; `diff` üzerindeki `--float-tolerance` bunu tek bir çalıştırma için geçersiz kılar. Bkz. [Kayan nokta toleransı](/docs/concepts/float-tolerance).
