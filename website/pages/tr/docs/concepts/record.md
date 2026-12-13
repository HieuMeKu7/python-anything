---
title: Record
description: record, orijinali üretilmiş uç durumlar, anlamsal tuzaklar, kendi testleri ve sizin girdilerinizle çalıştırır ve sonuçları cases.jsonl olarak kaydeder.
---

# Record

```sh
python-anything record <crate>
python-anything record <crate> --from-tests -- npx jest      # ya da: -- pytest
python-anything record <crate> --inputs extra.jsonl
```

`record`, orijinal fonksiyonları çalıştırır ve her birinin döndürdüğünü ya da fırlattığını crate'in yanındaki `cases.jsonl` dosyasına kaydeder: portun eşleşmesi gereken davranış. Sonradan çıkan bir uyuşmazlık bir davranış farkıdır: kaydı değil, portu düzeltin.

## Vakalar nereden gelir

- **Üretilmiş uç durumlar**: ASCII olmayan karakterler, emoji, `-0`, `NaN`, float beklenen yerde int'ler ve daha fazlası (`--count` fonksiyon başına kaç tane olacağını belirler).
- Her parametrede **anlamsal tuzaklar**: string uzunluğu ve büyük/küçük harf, işaretli bölme, taşma sınırları, float yazdırma, map ve sıralama düzeni.
- Regex kullanan bir dosyadaki her fonksiyon için **regex tuzakları**: Türkçedeki noktasız `ı`, Kelvin işareti, uzun s, Arap-Hint rakamları, satır ayırıcıları, son sigma, zero-width joiner'lar.
- **Orijinalin kendi testleri**: `--from-tests -- <test command>`, test takımının birimin export edilen fonksiyonlarına yaptığı her çağrıyı kaydeder (herhangi bir runner ile TS/JS, pytest veya unittest ile Python). Kaynak sonrasında geri yüklenir. vercel/ms'te 167 Jest testinden 340 çağrı yakaladı.
- **Sizin girdileriniz**: satır başına bir `{"fn": name, "args": [...]}` içeren `--inputs cases.jsonl`. Gerçek girdiler ekleyin (production örnekleri, hata raporları); prod'u bozan kullanıcı girdisi nadiren bir üretecin aklına gelir.

Python'da çağıranlar `1`'i `1.0` kadar sık geçirir, bu yüzden kayıt her dört Python vakasından birinde tam sayı değerli sayıları int olarak geçirir.

## cases.jsonl içindeki işaretler

JSON `undefined`, NaN, Infinity, -0 veya tek başına surrogate'leri ifade edemez. Yapılandırılmış değerler, üretilen `index.cjs`'in çevirdiği işaretler taşır; yardımcılar crate'in `js.rs` dosyasındadır:

| İşaret | Anlamı |
| --- | --- |
| `{"$undefined": true}` | JavaScript `undefined` |
| `{"$num": "NaN"}` | JSON'un tutamayacağı bir sayı (`NaN`, `Infinity`, `-0`) |
| `{"$utf16": [...]}` | tek başına surrogate'ler için UTF-16 kod birimleri olarak verilmiş bir string |

Bir fonksiyonun sözleşmesi dışındaki C girdileri orijinali çökertebilir. C sürücüsü her vakayı fork edilmiş bir alt süreçte çalıştırır ve `crash: SIGSEGV` kaydeder; C'nin davranışı tanımsız olduğundan `diff` orada portun her davranışını kabul eder.

## Durum başına bir çalıştırma

`record` orijinali her durum için bir kez çalıştırır ve aldığı değeri kaydeder. Her çalıştırmada değişen bir sonuç (saat, rastgele sayılar) olduğu gibi kaydedilir ve hiçbir port onunla eşleşemez: `record --pin-clock` ile kaydedin (napi bridge ile TS/JS ve Python); bu, record, diff ve gate sırasında zamanı ve rastgele sayıları sabitler. Ya da zamanı ve seed'i parametre olarak verin. Her durumu iki kez çalıştırıp farklı olanı wildcard'a çevirmek, bütün bir uygulama için `app record`'un işidir: bkz. [Kaydet ve yeniden oynat](/docs/whole-apps/record-replay).

## Kayıt orijinalini hatırlar

`record`, birimin dosyalarının bir parmak izini kaydeder (`recorded-from.json`). Orijinal daha sonra değişirse, orijinalin eskiden yaptığına karşı geçmek yerine, siz yeniden kaydedene kadar `diff` eskimiş kaydı bildirip 1 koduyla çıkar (tüm durumlar eşleşse bile) ve `gate` başarısız olur. Bkz. [Diff](/docs/concepts/diff#stale-recordings).

## TypeScript'e özgü ayrıntılar

`record`, TS kaynaklarını olduğu gibi çalıştırır: bir Node resolve hook'u bundler tarzı import'ları izler (`./errors`'tan `./errors.ts`'e), repoda hiçbiri kurulu değilse `--resolve-from` npm paketlerini sağlar ve dönüştürme gerektiren TS (enum'lar, parametre özellikleri) `--experimental-transform-types` ile yeniden denenir. Doğrudan Node'da çalışamayan TS, `--module dist/x.mjs` ile derleme çıktısından ya da `--node-arg=--import=tsx` ile kaydedilebilir.

## Sayısal kod

Float'ların nadiren bit bit eşleştiği kod için `--float-tolerance` ile kaydedin. Bkz. [Kayan nokta toleransı](/docs/concepts/float-tolerance).
