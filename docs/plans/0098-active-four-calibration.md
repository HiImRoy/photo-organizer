# 0098 — 四类题材门槛与分差校准

- 状态：执行中；仅做离线校准与一次既有回归。
- 日期：2026-10-23

## 范围与数据

只复用 0097 的 `simplified-evaluation-manifest.json` 和 0095 A bank 已保存的 306 fit / 131 holdout raw 分数；不重推理、不打开缩略图或源图、不读写用户数据库、不修改生产代码、阈值配置、依赖或旧评估产物。目标类别固定为 `photo_portrait`、`photo_landscape`、`photo_wildlife`、`photo_still_life`；真值沿用 0097 的四类多标签与互斥 `photo_other` 映射。fit 是已暴露数据，131 条也是已反复研究过的旧内部回归集。

结果仅表示基于旧 raw 的 topic-only threshold/margin 候选。raw 不含 portrait subject/crop gate；出现 portrait 预测时，不得宣称完整生产链路已验证。先冻结 306 fit 参数，再允许读取并回归一次 131；holdout 不得改变阈值、margin 或选择结论。

## 冻结选择规则

1. 复用 0097 的 f32 sigmoid 聚合及 active4 全集 top1/top2 排序/tie-break；不让 disabled 类退出竞争排序。`photo_other` 不参加打分。threshold 与 margin 使用 `>=`。
2. 只评估共享 margin 候选 `[0, 0.0001, 0.0003, 0.001, 0.003, 0.01, 0.035]`，先转为 f32。对每个 margin 和每类，只从 306 fit 中该类成为 top1 的 f32 分数生成 threshold 候选。每个候选须满足正例支持、负例支持、预测支持都至少 8，precision 以整数比较 `TP*100 >= predicted*85`；选择 recall 最大者，平局取较高 threshold。无可行候选的类 disabled；其 GT 标签全部按 FN 计。
3. 对每个共享 margin，按四类 frozen per-class rules 在完整 306 fit 上计算 micro-F1；以精确整数分数比较选择 micro-F1 最高的 margin，完全相同则取较高 margin。参数与 fit 结果 create-new 冻结后，才读取 131 raw 一次，按同一规则做旧内部回归，不回调参数。
4. GT 指标以多标签逐类 TP/FP/FN 汇总 micro-P/R/F1；另报 active4 含标签图片的 any-hit。`photo_other` 与四类互斥，单列其 TP/FP/FN 和 active4 误入 other。fit 阈值拟合不能访问 holdout 标签或分数。采用建议要求旧 131 上每类 precision 至少 0.85、预测至少 8 张且 FN 少于现行规则；不能通过的类别不按 holdout 重选或移除。即使旧集指标通过，portrait topic-only 结果仍缺后续 portrait gate 验证，不直接宣称或接入完整链路。

## 产物与检查

只创建本计划、新 ignored run `evaluation-data/active-four-calibration-2026-10-23-run1/` 中的小型脚本、冻结参数 JSON、一次回归 JSON 和一份中文 `summary.md`，以及 `docs/handoff/2026-10-23.md` 的一段交接记录；若 run1 已存在则采用新后缀。产物不复制图片、hash 审计或生成 HTML。离线合成用例覆盖 threshold/margin 边界、disabled 不晋升、other 与多标签口径、fit 拟合不读 holdout。最后检查文档差异、产物路径与未覆盖 portrait gate 的限制。
