# 0086 — 离线标注器支持同图多题材

- 状态：已实现；jsdom 定向验证通过；浏览器视觉未验证
- 日期：2026-10-23
- 更新（2026-10-23）：本文记录 schema 2 的九题材多选实现基线；用户后续决定将两个离线标注器升级为 schema 3、active 八类，移除 `photo_street`（见 0088）。本文既有实现事实保留；生产仍为九题材。

## 目标与边界

将离线人工标注从单选扩展为可给同一张样本标注多个真实题材，用于独立校准真值。生产分类仍是单一 `primary` 预测；本计划不改变生产标签、阈值、筛选、数据库或推理，也不把多标签人工真值等同于生产预测。

保留现有 120 张样本、每个近重复组的抽样、组内关系及 calibration/holdout 分配。不得因改标注格式重抽样或更改分组。继续使用本地缓存缩略图，不读取私有照片，不运行模型或添加依赖。

## 数据与交互

- JSON schema 升为 2；每条标注用 `topic_labels: string[]` 保存零个或多个已选题材 ID。各题材可重叠；`unknown` 作为唯一值且与任何题材互斥。
- `pending` 与 `uncertain` 只表示工作流状态，不是真值，不作为负例、unknown 或校准输入。只有明确确认的题材集合或 confirmed unknown 才计入真值。
- 兼容 schema v1 的单选进度和导出 JSON：已确认单题材映射为单元素数组，已确认 unknown 映射为 `unknown`；pending、uncertain 及人像人数状态保留其语义。导入应校验数据并原子应用，schema 2 导出后可往返恢复。
- 人数选项仅在已确认且 `topic_labels` 含 `photo_portrait` 时显示；移除人像、切到 unknown、pending 或 uncertain 时清除人数值。多选其它题材不影响这一规则。
- 多标签用于描述人工真值，不代表运行时 primary 可多选。后续评估若消费该格式，Top-1/Top-3 命中任一真值题材即算命中，逐类、micro、macro 指标按集合计算；`unknown` 是独占拒识状态。`people_count` 是人像条件元数据，不参与题材指标分母。现有评估工具未接入 annotator JSON，本计划不扩展该工具。

## 验收与记录

- jsdom 定向检查覆盖多选/取消选择、unknown 互斥、v1 JSON 兼容、schema 2 往返、pending/uncertain 不进入真值，以及人像人数显示和清除。
- jsdom 定向检查通过，覆盖多选/取消、unknown、人像人数、v1 JSON 与无版本 local storage 迁移、v2 往返、重复 JSON key（含 Unicode 转义同名 key）、非法标签原子拒绝、特殊备注/CSV 和 storage 拒绝时仍可导出。
- 浏览器视觉检查未完成：CUA 拒绝打开 `fil[本机绝对路径已省略]
- 检查 120 张样本、组 ID、split 归属保持不变；此工作不执行模型评估，也不声称当前样本量足够。每个题材在 calibration 与 holdout 各自都须有至少 8 个独立近重复组正例和 8 个独立近重复组负例（`minimum_samples_per_class=8`）；不足时标为 insufficient 并补充独立组。多标签可让不同题材共享样本，但不能把每类门槛换算成九类单选时的固定 holdout 总数，也不能声称现有 40 张必定足够。
- 只运行与离线标注器行为和布局有关的检查；记录未执行的浏览器视觉、全项目测试/构建和模型评估。生产行为及数据不在本次验证范围。
