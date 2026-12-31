# 0106 — 题材证据保留与 v7 分类回退

## 目标

修复题材原始分数被 Places365 候选截断，以及当前 v7 分析完成后因缺少题材 evidence 而没有有效主分类的数据库投影。保持题材阈值、margin、提示词、模型和用户数据不变；不触发图库重分析。

## 实施范围

- 题材与 Places365 分别保留有界候选列表，不跨类别混排后截断；保留现有 Places365 候选上限，并保存完整的当前 7 个题材候选。
- 当前 v7 SigLIP 结果可由精确模型、模型版本、分析版本、taxonomy、资产 fingerprint，以及 768 维 / 3072 字节 embedding 证明已完成。成功完成且没有 active primary 时，仅在查询投影中归为 `photo_other`。
- v6 仍按既有 evidence / primary label 规则兼容；空 embedding、失败/未完成任务、错误 fingerprint 或版本不能生成回退分类。
- 对同一 SQL 表达式覆盖列表、详情、筛选和分组；加 synthetic SQLite 回归测试。

## 验收

- 弱题材分数不会被较高尺度的 Places365 分数挤出；两个来源各自有界且不跨来源截断。
- 合成 SQLite 验证 v7 合法 embedding 投影、缺失/空/错版本/错 fingerprint 不投影、v6 兼容，以及列表/详情/筛选/分组一致。
- 仅运行相关 Rust 测试与 `git diff --check`；不接触个人图库或数据库，不执行完整构建、安装或重分析。

## 执行记录

- 已实现：题材候选与 Places365 候选分别限量保存，移除两源合并后的 8 项截断；当前 v7 fallback 接受精确 SigLIP2 model/version/taxonomy/fingerprint 且为 768 维、3072 字节的 embedding。v6 分支仍只读取既有 evidence/primary label。
- 定向 synthetic 测试通过：弱题材候选与 Places365 列表合并后 7 个题材项全部保留；DB 测试验证详情、browse grid、主类筛选和 facet group 一致，空 embedding、错 fingerprint 不投影。共 2 项通过。
- 当前生产题材阈值与 margin 未修改；未运行全套 Rust 测试、全量构建、安装、重分析或模型校准。真实图库/数据库未访问。
