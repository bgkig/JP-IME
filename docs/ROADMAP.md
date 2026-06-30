# KOTOBA-X フェーズ別ロードマップ

各フェーズの **完了の定義 (DoD)** と現状。

## Phase 1 — 骨格 + proto + 最小 TSF TIP ✅ 完了
- [x] Cargo ワークスペース（6 クレート）
- [x] `proto/kotobax.proto`（Envelope/Request/Response/Event 全定義）
- [x] `kotobax-ipc`: protobuf 型生成 + length-prefix フレーミング（4 ユニットテスト緑）
- [x] `kotobax-dict`: LOUDS-trie + succinct bitvector（6 ユニットテスト緑）
- [x] `kotobax-tuner`: SimHash 近似重複検出（3 ユニットテスト緑）
- [x] `tip`: GUID/CLSID、COM クラスファクトリ、`DllGetClassObject`/`DllRegisterServer` 等、`ITfTextInputProcessorEx`+`ITfKeyEventSink`（Hello-IME のキー捕捉まで）
- [x] CI（Linux test + Windows target check/build）
- **DoD**: `cargo test` 緑（23 tests）、`cargo check --target x86_64-pc-windows-msvc` 緑。

## Phase 2 — 古典変換エンジン ⬜
- [ ] ValueDictionary（複数表記/読み）+ UserDictionary
- [ ] Connection-cost 行列（品詞接続）+ Segmenter
- [ ] Viterbi 最小コストラティス探索 → N-best 候補
- [ ] TSF composition / edit-session（実際の文字挿入・変換・確定）
- [ ] 候補 UI（renderer 最小版）
- **DoD**: Notepad で「きょうはいいてんき」→「今日はいい天気」変換が動作。

## Phase 3 — ニューラル推論ホスト ⬜
- [ ] ONNX Runtime 統合（DirectML / CUDA / NPU EP 選択）
- [ ] decoder-only Transformer 推論（KV キャッシュ + プレフィックス共有）
- [ ] 投機的デコーディング（古典 draft → ニューラル verify、1step 完了率 ≥85% 目標）
- [ ] Trie-guided constrained decoding（幻覚ゼロ保証）
- **DoD**: 自社評価セットで Top-1 ≥ 92%（実測）、P95 ≤ 80ms（NPU/GPU）。

## Phase 4 — ライブ変換・予測・注釈・メタコマンド ⬜
## Phase 5 — 個人最適化（UIA 観測 + MinHash + LoRA + 代理チューニング）⬜
## Phase 6 — セキュリティ（暗号化 DB / パスワード欄 / ACL / 署名）⬜
## Phase 7 — ベンチ・E2E・性能チューニング ⬜
## Phase 8 — インストーラ・自動更新・配布 ⬜
