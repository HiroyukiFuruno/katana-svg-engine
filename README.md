# KatanA SVG Engine

KatanAのSVGパーサー、フォント選択、テキスト整形とラスタライズを提供します。移植元は [KRR `805d1992`](https://github.com/HiroyukiFuruno/katana-render-runtime/tree/805d199265c015b515af11f3e5db640a59203d04) です。

SVGとフォントのテストはこのリポジトリで実行します。実HTMLセッションを必要とする診断はHTML側から起動し、フォント選択と証跡の検証にこのライブラリの `test-support` を使います。

`tests/svg-engine-fixtures/` にパーサー・描画のfixture、公開フォントと由来を、`tests/fixtures/` に文字組みとSVGの境界テスト用fixtureを収録しています。vendored SVG実装のライセンスは `vendor/svg-engine/` にあります。

```sh
cargo test --locked --all-features
```
SVG・フォント描画と検証を担うKatanA共通ライブラリ
