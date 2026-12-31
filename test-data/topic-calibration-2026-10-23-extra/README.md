# 题材校准素材（2026-10-23）

已生成 280 张：200 张 calibration、80 张独立 holdout。双击 `public/index.html` 开始标注。本批 dataset 和进度独立于旧120张；旧样本、标注及 split 保留。JSON 可导入恢复或导出；CSV 仅供导出。

标注器支持七个活动题材多选，unknown 与具体题材互斥；街拍和交通工具已退出 active 类别。页面使用 schema 4，支持导入 v1–v4 JSON 与 localStorage。含旧街拍或交通工具的记录会保留完整历史标签、人数、状态和备注，并标记待复核；只有明确选择现行题材或 unknown 才完成复核。历史使用 `legacy_history` 数组；v3 的旧 `legacy` 对象仅作为迁移输入。新 dataset ID 和 localStorage key 保持不变，避免丢失已有进度。旧的 `labels/annotations-v2.json` 和 `labels/annotations-v3.json` 模板保留；当前导出 schema 为 4，CSV 保留 legacy summary 并增加 `legacy_history_json`。

图片为不超过 640 像素的有界缩略图；源文件只读，不回写。去重会排除与旧组相连的整组，每组仅取一张。

本批未校准，不保证覆盖七类，也不保证每题材在每个 split 都达到 8 个独立正例和 8 个独立负例。标注后须逐类检查；holdout 用于独立评估。多标签不保证每个题材都满足数量门槛。

私有映射见 `private/complete-group-map.csv`，生成记录见 `private/selection-report-provenance.json`。素材目录除 README 外均被 Git 忽略；不要分享 private 内容。素材已生成，无需运行 `prepare.py`；脚本会拒绝覆盖现有输出。
