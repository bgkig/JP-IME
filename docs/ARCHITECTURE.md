# KOTOBA-X アーキテクチャ

## 1. 設計原則と trade-off

| 決定 | 理由 (trade-off) |
| --- | --- |
| **4 プロセス out-of-process** | ニューラル推論は不安定要因（OOM、ドライバクラッシュ、GPU ハング）を抱える。Mozc の 3 層（client TIP / server / renderer）を拡張し、ブローカを挟むことで engine プロセスが落ちてもアプリに波及させない。代償: IPC レイテンシ（→ shared-memory ring buffer と protobuf varint で吸収）。 |
| **IPC = Protocol Buffers + 4B LE length-prefix** | スキーマ進化耐性（DLL と exe が別更新サイクルでも壊れない）。JSON より小さく、bincode より相互運用しやすい。ホットパス（1文節変換）を <4KB に保つ。 |
| **TIP = Rust + `windows` crate** | TSF は COM。長寿命の COM オブジェクトグラフで UAF/二重解放を避けるため Rust を選好。`panic = "abort"` で COM 境界を越える巻き戻しを禁止。 |
| **古典 LOUDS-trie + ニューラル verifier のハイブリッド** | 古典エンジンは (1) ニューラルの draft、(2) フォールバック、(3) 解釈可能性。Trie-guided constrained decoding でLLM 幻覚（読みと不一致な漢字）を構造的に排除。 |
| **renderer = C# / WinUI 3** | Fluent/Mica/Acrylic と DPI 対応が最小コスト。Rust 側とは別プロセスなので言語混在の不利益は IPC のみ。 |

## 2. プロセスとクレート対応

| プロセス | クレート / 言語 | 役割 |
| --- | --- | --- |
| `kotobax_tip.dll` | `tip/` (Rust, cdylib) | TSF TIP。キーイベント受信、合成（composition）管理、候補確定。 |
| `kotobax-broker.exe` | `broker/` (Rust, tokio) | Named Pipe 受け口、engine 監視・再起動、リクエスト多重化。 |
| `kotobax-engine.exe` | `engine/` (Rust + ONNX interop) | 古典ラティス変換 + ニューラル推論ホスト。 |
| `kotobax-renderer.exe` | `renderer/` (C#, WinUI3) | 候補ウィンドウ、ライブ変換オーバーレイ。 |
| 共有 | `crates/kotobax-ipc` | protobuf 型 + フレーミング（全 Rust プロセス共通）。 |
| 共有 | `crates/kotobax-dict` | LOUDS 辞書データ構造。 |
| 補助 | `tuner/` | 個人最適化（SimHash → LoRA）。 |

## 3. IPC フレーミング

各フレーム = `u32 length (LE)` + `protobuf payload`。
- 最大 16 MiB（`MAX_FRAME_LEN`）。超過は接続切断（DoS 防御）。
- ホットパスは <4KB。`bench/` でフレーム化コストを sub-µs で検証予定（Phase 7）。
- 実装: `crates/kotobax-ipc/src/frame.rs`（`FrameReader` がストリームから逐次デコード）。

## 4. 耐障害設計

- engine プロセス死 → broker が検知し 200ms 以内に再起動（`EngineRestarted` イベントを TIP に通知）。
- 未確定文字列は TIP 側で保持し、engine 復帰まで古典フォールバックで継続。
- `broker/src/correlation.rs::Correlator::drain()` で in-flight リクエストを即時失敗させ、TIP を古典経路へ退避。

## 5. データ構造: LOUDS-trie（古典レイヤ）

- succinct bit vector（`bitvec.rs`、rank9-lite + 二分探索 select）で ~2bit/ノード。
- 200 万語彙でもポインタ trie の数分の一のメモリ（<350MB 常駐予算に寄与）。
- `common_prefix_search` がラティス構築の各読み位置の候補語を供給。

## 6. セキュリティ境界（Phase 6 で実装、設計は確定）

- 全 IPC は同一ユーザセッション制限（Named Pipe ACL: `O:BAG:BAD:(A;;GA;;;<user SID>)` 相当）。
- パスワード/シークレット欄検知時は `InputContext.is_password/is_secret` を立て、engine が学習・候補・ログを全停止。
- ローカル DB は AES-256-GCM、鍵は Windows DPAPI 保護。

## 7. 未確定事項（明示）

- **NPU EP の選定**: DirectML NPU EP と OpenVINO のどちらを既定にするかは、対象 NPU（Intel Core Ultra / AMD XDNA / Snapdragon X）のドライバ成熟度を Phase 3 で実測して決定。現時点では**未確定**。
- **モデル容量 300M vs 600M**: 精度/レイテンシ/メモリのパレートを Phase 7 ベンチで確定。デフォルトは未確定（仮に 400M で設計）。
- **shared-memory ring buffer の具体実装**: Windows の named file-mapping (`CreateFileMappingW`) ベースで設計するが、broker↔engine の同期プリミティブ（イベント vs futex 風）の最終選択は Phase 2 で確定。
