# dict/ — 辞書ビルダー + 語彙ソース（Phase 2）

LOUDS 辞書のビルドツールと 200 万語彙の生辞書ソースを格納予定。
語彙源: Sudachi-Core + mecab-ipadic-NEologd 派生 + UT 辞書相当（固有名詞・新語・スラング・絵文字読み・専門用語）。
データ構造は `crates/kotobax-dict`（実装済み LOUDS-trie）を使用。
