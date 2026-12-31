# ringstack の開発計画

**直近 N 件を保持し、最新の要素から参照できるスタック**として育てる。最初に容量 0 の問題を解消する。次に、満杯で押し出された値を利用者が受け取れるようにする。固定容量のまま、用途に応じてインライン版とヒープ版を選べるようにする。

評価対象は v0.3.0（`6a3d092`）。以下のバージョンは作業順の目安で、公開予定や API の確定仕様ではない。チェック済みの項目は実装・検証済み。

## 維持したい価値

`RingStack<T, const N: usize>` は容量を型で表す。満杯で `push` すると最古の要素が返り、`len()` は N にとどまる。空でなければ `peek()`、`get(0)`、`[0]`、`iter().next()` が同じ最新の要素を指す。`pop()` も最新の要素を取り出す。

| 容量 3 での操作 | 操作後の要素（最新順） | 戻り値 |
| --- | --- | --- |
| `push(1)` | `[1]` | `None` |
| `push(2)` | `[2, 1]` | `None` |
| `push(3)` | `[3, 2, 1]` | `None` |
| `push(4)` | `[4, 3, 2]` | `Some(1)` |
| `push(5)` | `[5, 4, 3]` | `Some(2)` |
| `pop()` | `[4, 3]` | `Some(5)` |

ゲームでは `history.get(10)` で 10 フレーム前の状態を参照できる。履歴が足りなければ `None` が返る。ほかにも、エディタの Undo、デバッグ用のイベント履歴、パーサーやストリーム処理での過去の値の参照、センサーの直近 N サンプルを使う移動平均に向く。

| 比較項目 | `Vec<T>` | `VecDeque<T>` | v0.3.0 の `RingStack<T, N>` |
| --- | --- | --- | --- |
| 最大件数と最古要素の破棄 | 呼び出し側で管理 | 呼び出し側で管理 | 型と `push` が保証 |
| 最新要素の位置 | `push` なら末尾 | `push_front` なら先頭 | 常に先頭 |
| 両端の操作 | 先頭の挿入・削除は O(n) | 両端を効率よく操作できる | 最新側のスタック操作に特化 |
| 要素の格納先 | 通常はヒープ | 通常はヒープ | ヒープ上の `Vec<Option<T>>` |

正の容量なら `VecDeque` でも、満杯時に `pop_back()` してから `push_front(value)` すれば同じ順序になる。ringstack を選ぶ理由は、この処理を各呼び出し元に書かずに済み、容量と順序の規則が型から分かることにある。

### v0.3.0 の評価

| 観点 | 評価 | 理由 |
| --- | --- | --- |
| コンセプト | A | 何件前の値かを添字で表せる |
| シンプルさ | A | 外部依存も `unsafe` もない |
| 正確性 | B | 正の容量での比較テストは成功。容量 0 で複数の操作がパニックになる |
| API | B | 基本操作は揃っている。標準トレイトや可変アクセスに改善余地がある |
| メモリ効率 | B− | `Option<T>` のサイズは型に依存する。比較測定は未実施 |
| テスト | B | 基本動作を確認できる。内部配置に依存する検証が多い |
| ドキュメント | C+ | 用途、個別の API 仕様、境界条件の説明が少ない |
| 差別化 | B− | 固定容量を活かしてヒープ確保をなくせる可能性がある |

## v0.3.1 — 正確性と保守性

### 容量 0 の互換性

v0.3.0 では容量 0 でも構築できたが、空のバッファを参照する操作や位置の計算でパニックが発生した。v0.3.1 では構築可能な型を維持する。

- [x] v0.3.1 では容量 0 への `push` は入力を即座に破棄する。`peek`、`pop`、`get` は `None` を返し、反復は空になる。添字アクセスはほかの容量と同様に範囲外でパニックになる。
- [x] 容量 0 と 1 を含む回帰テストを [tests/common/history.rs](tests/common/history.rs) に追加する。
- [x] 最低サポート Rust バージョン（MSRV）を 1.57 とし、Rust 1.57.0 でテストする。

### 基本 API と内部処理を整理する

- [x] `is_empty()` と `Default` を追加する。`Default` は `T: Default` を要求せず `new()` に委譲する。
- [x] [`push()`](src/lib.rs#L130-L137) の `-> ()` を省き、一時値との `swap` を直接代入に置き換える。押し出された値を返す場合は `Option::replace` を使う。
- [x] 容量 0 を除外したうえで、次の位置を `(self.index + 1) % N`、長さを `(self.len + 1).min(N)` で表す案を検討する。
- [x] [`pop()`](src/lib.rs#L140-L150) は `let value = self.buffer[self.index].take()?;` で空なら即座に返す。値がある場合だけ位置を一つ戻し、長さを減らす。
- [x] [`get()`](src/lib.rs#L169-L179) と [`Index`、`IndexMut`](src/lib.rs#L396-L409) の境界判定を `index < self.len` に統一し、物理位置の計算を共通化する。`Index` の余分な参照を除く。
- [x] [Cargo.toml](Cargo.toml) の `keyword` を `keywords` に修正する。候補は `["ringbuffer", "stack", "circular-buffer", "history"]`。分類に `categories = ["data-structures"]` を追加する。
- [x] `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test`、`cargo test --release` を実行し、Cargo の manifest 警告も解消したことを確認する。

### 公開 API の振る舞いをテストする

v0.3.0 では `cargo test --offline` でユニットテスト 8 件とドキュメントテスト 1 件が成功した。`cargo clippy --offline --all-targets` では Clippy の警告 5 件と Cargo の警告 1 件を確認した。

一時ディレクトリで追加した比較テストはデバッグ・リリース両方で成功した。容量 0 の追加テストでは上記の 4 操作でパニックを再現した。v0.3.1 で比較テストと容量 0 の回帰テストを収録した。

- [x] 容量 1、2、3、5 について、長さ 12 の `push` と `pop` の全 4,096 通りを容量ごとに実行する比較テストを収録する。
- [x] 参照実装は `VecDeque` の `push_front` 後に `truncate(N)` し、取り出しに `pop_front` を使う。各操作後に戻り値、長さ、先頭、範囲外を含む `get`、反復順序、`iter_mut` による変更を照合する。
- [x] 複数周の上書き、空の状態での連続 `pop`、その後の再利用を検証する。
- [x] `Drop` の呼び出し回数を記録し、上書き、取り出し、繰り返しの `pop` で空にする操作、スタック破棄を通じて各値が一度だけ破棄されることを確認する。
- [x] `Clone` を実装しない型でも基本操作ができることを確認する。
- [x] [内部配置を検査するテスト](src/lib.rs#L411) を公開 API 中心に整理する。より長い操作列は参照実装とのプロパティテストで補う。

### README と Rustdoc を整える

- [x] [README.md](README.md) をクレートのドキュメントとして [src/lib.rs](src/lib.rs) に取り込み、変更履歴を [CHANGELOG.md](CHANGELOG.md) に分ける。
- [x] 冒頭で「直近 N 件を保持し、満杯なら最古の値を自動的に破棄する」と説明する。次の例で最新順の添字を示す。

```rust
use ringstack::RingStack;

let mut history = RingStack::<&str, 3>::new();
for value in ["A", "B", "C", "D"] {
    history.push(value);
}
assert_eq!(history.len(), 3);
assert_eq!(history[0], "D");
assert_eq!(history[1], "C");
assert_eq!(history[2], "B");
```

- [x] Undo やフレーム履歴の例と、`VecDeque` で同じ動作を実現する場合との違いを載せる。
- [x] 現行の初期化は O(N)、`push`、`pop`、`peek`、添字アクセスは O(1)、全件走査は要素数に比例すると明記する。要素自身の破棄コストは別に扱う。
- [x] 「追加の確保なし」の範囲を既存インスタンスの `push` と `pop` による内部バッファの再確保に限定する。`clone()` はバッファを複製する。
- [x] 公開型と各メソッドに Rustdoc を付ける。容量の制約、空や満杯での戻り値、反復順、範囲外での `None` とパニックの違いを記載する。

## v0.4.0 — 履歴を活用する API

### 容量 0 を引き続き許可する

- [x] `RingStack<T, 0>` は引き続き構築できる。`push(value)` は `Some(value)` を返し、スタックは空のままになる。呼び出し側は容量を 0 にするだけで履歴の保存を無効にできる。構築を禁止すると、この使い方をしている既存のコードがコンパイルできなくなる。

### 優先度高 — 押し出された値を返す

- [x] 値を追加するメソッドを一つに絞り、`push(&mut self, value: T) -> Option<T>` に変更する。戻り値が不要なら `stack.push(value);` のままでよい。`()` を期待する `for_each(|v| stack.push(v))` は `for_each(|v| { stack.push(v); })` に変更する。
- [x] 書き込み先の `Option::replace` で、空きがあれば `None`、満杯なら最古の値を `Some(old)` で返す。容量 0 では入力を `Some(value)` で返し、スタックは空のままにする。
- [x] 容量 2 に 10、20、30 を入れたときの戻り値が順に `None`、`None`、`Some(10)` となり、履歴が `[30, 20]` になることをテストする。

押し出された値を合計から引けば、毎回全件を走査せずに移動平均を更新できる。

```rust
use ringstack::RingStack;

let mut samples = RingStack::<f64, 100>::new();
let mut sum = 0.0;
for value in [1.0; 101] {
    sum += value;
    if let Some(old) = samples.push(value) {
        sum -= old;
    }
    let average = sum / samples.len() as f64;
    assert_eq!(average, 1.0);
}
```

### 優先度高 — 状態確認と可変アクセス

- [x] `is_full()` と `capacity()` で満杯かどうかと最大件数 N を取得できるようにする。容量 0 は空かつ満杯とする。
- [x] `clear()` で全要素を破棄し、バッファを再利用できるようにする。
- [x] `get_mut()` と `peek_mut()` を追加する。範囲外または空なら `None` を返す。`Index` と `IndexMut` は `get` と `get_mut` に委譲する。
- [x] `IntoIterator` を実装し、`for value in &history` と `for value in &mut history` で最新順に走査できるようにする。`for value in history` も最新順に値を取り出し、イテレータの破棄時に残りの値を破棄する。

### 反復と標準トレイト

現行の [`iter()` と `iter_mut()`](src/lib.rs#L196-L213) はバッファを二つのスライスに分け、各スライスを逆順につなぐ。要素ごとの剰余演算を避けつつ、安全な Rust で可変参照も返せる。この利点を維持する。

- [x] `DoubleEndedIterator` を提供し、`history.iter().rev()` で最古から表示・再生できるようにする。未使用スロットを除いた範囲を先に確定し、前後から交互に取得する場合もテストする。
- [x] `ExactSizeIterator` で残り件数を取得できるようにする。`FusedIterator` で終了後は常に `None` を返すことを保証する。
- [x] `FromIterator` と `Extend` を追加する。入力順に `push` した場合と揃え、`(1..=10).collect::<RingStack<i32, 3>>()` の反復結果を `[10, 9, 8]` にする。
- [x] `PartialEq` と `Eq` を実装する。内部の開始位置が違っても、長さと最新順の要素が等しければ等しいと判定する。
- [x] 最古の要素を参照する `oldest()` を追加する。空なら `None` を返す。

## v0.5.0 候補 — インライン版とヒープ版の提供

標準の `RingStack` は固定長配列を内蔵する。v0.4 と同じくバッファをヒープに置くには `HeapRingStack` を使う。[格納方式の比較と測定結果](STORAGE.md) に選定理由と移行時の注意点をまとめた。

### 公開 API と移行方針

- [x] `alloc` 有効時に `RingStack::new_heap()` から `HeapRingStack::new()` を呼び出す。

```rust
use ringstack::{HeapRingStack, RingStack};

let small = RingStack::<i32, 32>::new();
let large: HeapRingStack<i32, 1_000_000> = RingStack::new_heap();
```

- [x] 従来の型名をヒープ版に残す案と比較し、アロケータの有無にかかわらず同じ `RingStack` を利用できる構成を採用した。
- [x] 破壊的変更を [CHANGELOG](CHANGELOG.md) に記載し、大容量の利用者向けに [移行例](README.md#upgrading-from-04) を追加した。
- [x] ストレージを型引数に持つ共通実装と型エイリアスを使い、両コンストラクタでバッファ長を N に固定した。
- [x] [共通テスト](tests/common/history.rs) で上書き、取り出し、添字、可変反復、要素の破棄を両型で確認した。

### `no_std` と Cargo features

- [x] インライン版は `core` のみで利用できる。既定で有効な `alloc` feature でヒープ版を追加する。
- [x] 標準環境で両型をテストし、`thumbv7em-none-eabi` 向けに `alloc` の有無を切り替えてビルドした。

### 内部表現と性能の検証

- [x] `[const { None }; N]` と関連定数を比較し、`T: Copy` が不要な `const fn new()` を実装した。
- [x] 2 種類の `Box` への変換を試し、ヒープ版に `Box<[Option<T>]>` を採用した。構築時に `T: Clone` や `T: Copy` は不要。
- [x] [小さなスタックで大容量の構築・複製](tests/history.rs) をデバッグとリリースの両方で確認した。
- [x] 値と `Option` のサイズを比較し、構造体本体とヒープ領域を分けて記録した。
- [x] [測定コード](tools/storage_bench.rs) で容量と要素サイズを変え、初期化、満杯時の追加、取り出し、添字、循環後の走査を `VecDeque` と比較した。
- [x] スタック使用量と値の移動、既存利用者への影響を踏まえて格納方式を決めた。外部依存や `unsafe` を必要とする実装は採用しなかった。

## v1.0.0 候補 — 仕様の安定化

- [ ] 容量制約、上書き時の所有権、添字と反復の順序、メモリ確保、MSRV を公開仕様として確定する。
- [ ] README、Rustdoc、変更履歴と実際の挙動を照合する。互換性を損なう変更には移行例を付ける。
- [ ] 公開 API のテストと対象環境でのビルドを通し、安定版として公開できるか判断する。

当面は非同期 API、スレッド間共有の仕組み、ロックフリー化、多数の設定オプションを追加しない。固定容量の履歴を小さな API で扱えることを優先する。
