---
title: リフト
description: app lift は、リプレイがフォールバック率 0 で合格し、すべてのユニットが gate に合格した時点で、rust/app を純粋な Rust アプリにします。
---

# リフト

リプレイがフォールバック率 0 で合格し、すべてのユニットが gate に合格したら、純粋な Rust アプリにします:

```sh
python-anything app lift .
```

- `app lift` は両方の条件が満たされるまで拒否し、何が妨げているかを示します: まだフォールバックしているケース、まだスタブのままのグルーコード、gate に失敗しているユニットです。
- 元の実装が提供するもの（ソースから読み取ったエクスポート、コマンド、フラグ、ルート、環境変数、エラーパス）である obligation が未決定の間も拒否します。記録されたケースが実行しない obligation は `python-anything obligations waive <id>... --reason "<why>" --repo <repo>` で放棄し、台帳が完全だと証明できないファミリーは `python-anything obligations attest <family>... --reason "<why>" --repo <repo>` で証明します。`python-anything obligations <repo> --check` が残りを一覧にします。
- まずコピー上で、フォールバックのパスとキルスイッチを取り除き、各ユニットのクレートを `rust/app` の普通のライブラリ（`cdylib`、バインディング、生成されたラッパーなし）にし、`rust/app/tests/app_cases.rs` を追加します。これは `cargo test` で trycmd を使って `rust/app-cases` を実行するので、CI には cargo 以外何も必要ありません。
- それからリフトのチェックリストを実行します: すべてのユニットと `rust/app` に対する fmt、clippy `-D warnings`、テスト、`rust/DECISIONS.md` に記載されたすべてのターゲットのビルドまたはチェック（インストールされている場合）、実行時に読み込まれるファイルと埋め込まれていないアセットフォルダ、そして純粋なバイナリでのリプレイです。すべてに合格した場合にのみ、変更が書き戻されます。元の実装には一切手を加えません。

## リフトの後

ユニットにはもうバインディングがありません。json-server では、各クレートの `tests/recorded.rs` が移植版に対して記録ケースをリプレイします: 3,399 件すべてが `cargo test` で、514 件の HTTP ケースと並んで実行されます。

元の実装がなくなったら、Rust を自由に再構成してください。`app replay` は引き続き挙動を証明します。

## そして切り替える

ワークフロースキルに従い、エージェントはできることを行い、`rust/cutover.sh` を書きます。これはあなたにしかできないステップ（デプロイ、DNS、シークレット）のための対話式スクリプトで、各ステップに戻る手段があります。
