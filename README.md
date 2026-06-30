# KOTOBA-X — 次世代 Windows 日本語 IME

> iOS / macOS 標準 IME（Transformer ライブ変換）と azooKey/Zenzai を、変換精度・文脈理解・応答速度・個人適応・プライバシー・拡張性で凌駕することを目標とする、フルスクラッチの Windows 日本語 IME。

**ステータス: Phase 1（モノレポ骨格 + IPC スキーマ + 古典辞書コア + 最小 TSF TIP）完了。**

---

## ⚠️ 重要な前提（誇張なしの正直な現状）

このリポジトリは仕様（プロジェクトスコープ）に対する **段階的実装** です。OUTPUT CONTRACT 第1条「推測・幻覚を禁ず」に従い、**実装済み**と**未実装（設計のみ／未確定）**を明確に区別します。

| 項目 | 現状 |
| --- | --- |
| Cargo ワークスペース骨格 | ✅ 実装・ビルド確認済み |
| IPC プロトコル（protobuf + フレーミング） | ✅ 実装・テスト済み（Linux CI 検証可） |
| LOUDS-trie 古典辞書コア（succinct bitvector + rank/select） | ✅ 実装・ユニットテスト済み |
| SimHash 近似重複検出（個人最適化の前処理） | ✅ 実装・テスト済み |
| TSF TIP の COM 登録・GUID・クラスファクトリ | ✅ コード実装済み（Windows ビルド未リンク検証 — 後述） |
| TSF キーストローク → 「あ」挿入（Hello IME） | 🟨 キーイベントシンクまで実装。実際の edit-session 挿入は Phase 2 |
| Viterbi ラティス変換 | ⬜ Phase 2（未実装） |
| ニューラル推論（ONNX/DirectML/CUDA/NPU） + 投機的デコーディング | ⬜ Phase 3（未実装） |
| ライブ変換・ゴースト予測・意味注釈・メタコマンド | ⬜ Phase 4（未実装） |
| LoRA 個人最適化・UIA 観測 | ⬜ Phase 5（未実装） |
| 暗号化 DB・パスワード欄検知・ACL | ⬜ Phase 6（未実装） |
| ベンチ・E2E | ⬜ Phase 7（未実装） |
| インストーラ（WiX/MSIX/winget） | ⬜ Phase 8（未実装） |

### モデル学習についての正直な注記
300M–600M パラメータの Transformer を学習するには 5,000 万文超のコーパスと数百 GPU 時間が必要で、**この開発環境では学習を実行できません**。`model/` には**完全な学習・量子化パイプライン（PyTorch スクリプト）**を提供しますが、**学習済み重みは同梱しません**。これは幻覚を避けるための明示的な区別です。

### Windows ビルドについての正直な注記
本リポジトリは Linux サンドボックスで開発・検証しています。
- クロスプラットフォームなクレート（`kotobax-ipc`, `kotobax-dict`, `kotobax-tuner`, `engine` core, `broker` routing）は **Linux 上で `cargo test` 緑**、かつ `--target x86_64-pc-windows-msvc` で `cargo check` 通過を確認済み。
- `tip`（TSF TIP DLL）の Windows COM コードは `#[cfg(windows)]` でゲートしており、**完全リンクは Windows SDK + MSVC リンカが必要**です（CI の `windows-2022` ランナーで実施。`ci/ci.yml.template` (copy to `.github/workflows/ci.yml` to enable) 参照）。

---

## アーキテクチャ（4 プロセス out-of-process）

```
[App Process]
   └── kotobax_tip.dll        (TSF TIP, ITfTextInputProcessorEx)
            │  Named Pipe + Protocol Buffers (4B LE length-prefix, <4KB hot path)
            ▼
      kotobax-broker.exe        (IPC ルータ / engine 監視・200ms 以内再起動)
            │  shared memory + ring buffer
            ▼
      kotobax-engine.exe        (古典 lattice + ニューラル推論 host)
            │     └── ONNX Runtime / DirectML / CUDA / NPU
            └── kotobax-renderer.exe  (候補 UI / ライブ変換オーバーレイ, WinUI 3)
```

詳細は [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)。

## リポジトリ構成

```
kotobax/
├── proto/                  Protocol Buffers スキーマ（IPC の単一の真実）
├── crates/
│   ├── kotobax-ipc/        protobuf 型 + length-prefix フレーミング
│   └── kotobax-dict/       LOUDS-trie 古典辞書（succinct bitvector / rank-select）
├── tip/                    TSF TIP DLL（Rust + windows crate, cfg(windows)）
├── broker/                 IPC ブローカ（tokio）
├── engine/                 古典 + ニューラル変換エンジン
├── tuner/                  個人最適化（SimHash 近似重複 → Phase 5 で LoRA）
├── renderer/               候補 UI（C# / WinUI 3, Phase 4）
├── model/                  学習・量子化スクリプト（PyTorch, Phase 3）
├── dict/                   辞書ビルダー + 語彙ソース（Phase 2）
├── settings/               設定 UI（WinUI 3, Phase 4）
├── installer/              WiX MSI + MSIX + winget（Phase 8）
├── bench/                  1,000 文評価セット + 自動評価（Phase 7）
├── docs/                   設計ドキュメント
└── .github/workflows/      CI/CD
```

## ビルド & テスト

```bash
# 前提: Rust stable, protobuf-compiler
cargo test                                  # クロスプラットフォーム部の全テスト
cargo check --target x86_64-pc-windows-msvc # Windows ターゲットの型チェック
```

Windows DLL の本ビルド（要 Windows + MSVC）:
```powershell
cargo build --release --target x86_64-pc-windows-msvc -p kotobax-tip
# => target/x86_64-pc-windows-msvc/release/kotobax_tip.dll
regsvr32 kotobax_tip.dll   # 管理者権限。DllRegisterServer 経由で TSF 登録
```

## 数値目標（凌駕の定義 — 実測は Phase 7 で検証）

| 指標 | 目標 | 比較対象 |
| --- | --- | --- |
| Top-1 変換精度（自社1000文） | ≥ 92% | Zenzai ≈ 67% を 25pt 超 |
| 1文節変換 P50 / P95 | ≤ 30 / ≤ 80 ms (NPU/GPU) | — |
| ライブ変換キーストローク追従 P95 | ≤ 16 ms | 60fps 追従 |
| アイドル常駐メモリ | ≤ 350 MB | — |
| 量子化後モデルサイズ | ≤ 400 MB | zenz 90M を容量で凌駕 |
| オフライン完結率 | 100%（クラウド送信デフォルト 0） | — |

> 目標値であり、Phase 7 のベンチ実測まで断定しません（振る舞いルール準拠）。

## ライセンス
Apache-2.0
