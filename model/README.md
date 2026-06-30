# model/ — 学習・量子化パイプライン（Phase 3）

decoder-only Transformer（300M–600M, byte-BPE, ctx≥4096）の学習スクリプト（PyTorch）と量子化（Q4_K_M/Q5_K_M/Q8_0）を格納予定。
**学習済み重みは同梱しません**（学習に5,000万文超コーパス+数百GPU時間が必要なため）。
